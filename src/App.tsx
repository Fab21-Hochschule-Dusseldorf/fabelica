import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { emitTo } from "@tauri-apps/api/event";
import { message } from "@tauri-apps/plugin-dialog";
import {
  Camera, Code, Component, Copy, FilePlus, FlipHorizontal2, FolderOpen, MousePointer2, Move, Network, Pause, Play, Redo2, RotateCw, Save,
  BookOpen, Circle, Pentagon, Plus, Scissors, X, ScrollText, SlidersHorizontal, Spline, Square, Search, Settings, Tag, Type, Undo2, Zap,
  PictureInPicture2, Box, MonitorCog,
} from "lucide-react";
import { Schematic } from "./Schematic";
import { Measurements, Waveform } from "./Waveform";
import { PoleZero } from "./PoleZero";
import { ExampleTree } from "./Examples";
import { checkForUpdate, installUpdate, useUpdate } from "./updater";
import { Dialogs } from "./Dialogs";
import { Activity, Spinner, useActivity } from "./activity";
import { StartProgress } from "./StartProgress";
import { Boundary } from "./Boundary";
import { analysesOf, closeTab, couplingTargets, currentTab, dirOf, fileName, isModelicaDoc, isSymbolDoc, viewOf, placeSymbol, plotKind, probeMode, redo, refreshGit, selectTab, simulate, undo, useS, useStatus, clock, moHalt, moPause, moRunning, moSet, moSnapshot, moStop, setMoMode, setView, setPace, addTrace, removeTrace, runState, sendPlotState, setTimeA, timeA } from "./store";
import { History } from "./History";
import { Faceplates, IconInspector, Manual, MoBrowser, MoInspector } from "./MoPanels";
import { LinearPanel, useLinearOut } from "./LinearPanel";
import { ApcPanel } from "./ApcPanel";
import { IdentPanel } from "./IdentPanel";
import { LearnPanel } from "./LearnPanel";
import { TestsPanel } from "./TestsPanel";
import { isLink, LoopPlanPanel } from "./LoopPlanPanel";
import { RequirementsPanel } from "./RequirementsPanel";
import { View3D } from "./View3D";
import { Playback, runTime } from "./Playback";
import { usePick } from "./lib/usePick";
import { useView3dOut, view3dWindow } from "./View3DWindow";
import { CheckLog, ProblemCount, ProblemsPanel, useProblems } from "./problems";
import { mirror, modelSub, rotate, signalKind } from "./geom";
import { ANALYSES, si, siFixed, tokens } from "./spice";
import { MoEditor, NetlistView } from "./MoEditor";
import { deleteSelection, duplicate, newItem, placeFlag, transform } from "./actions";
import { ContextMenu, openMenu } from "./Menu";
import { Toolbar, ToolbarButton, ToolbarSeparator, ToolbarSpacer } from "./ui/toolbar";
import { StatusBar, StatusSegment } from "./ui/status-bar";
import { initializeTheme, updateThemePreference, type ThemeMode } from "./lib/theme";
import { logRuns } from "./lib/logRuns";
import { cn, keys } from "./lib/utils";
import { blockSymbol, boot, dropAction, dropFiles, newDiagram, newSchematic, newSymbol, newWindow, openFile, openLibExample, openNamedExample, openSheet, openSymbolOf, saveFile } from "./document";
import { bar, command, moveTool, onKey, togglePanel } from "./commands";
import { prefs } from "./prefs";

/** Phasor as magnitude ∠ phase in degrees, the way the lecture writes it (230 V ∠ −120.0°). */
const polar = (re: number, im: number, unit: string) => {
  const deg = (Math.atan2(im, re) * 180) / Math.PI;
  return `${si(Math.hypot(re, im), unit, 4)} ∠ ${(Math.abs(deg) < 0.05 ? 0 : deg).toFixed(1).replace("-", "−")}°`;
};

const glyph = (d: string) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeLinecap="round" strokeLinejoin="round"><path d={d} /></svg>
);
const G = {
  res: glyph("M2 12h4l1.5-4 3 8 3-8 3 8 1.5-4h4"),
  cap: glyph("M2 12h8M10 5v14M14 5v14M14 12h8"),
  ind: glyph("M2 12h2.5a2.5 2.5 0 0 1 5 0a2.5 2.5 0 0 1 5 0a2.5 2.5 0 0 1 5 0H22"),
  diode: glyph("M2 12h6M16 12h6M8 6v12l8-6zM16 6v12"),
  gnd: glyph("M12 3v9M4 12h16l-8 9z"),
  volt: glyph("M12 2v3M12 19v3M12 5a7 7 0 1 0 0 14a7 7 0 1 0 0-14M9 12c1-2.5 2-2.5 3 0s2 2.5 3 0"),
};

let booted = false;

/** That ngspice took the run's operating point from a transient run (see ngspice.rs), while its
 *  results are shown: the status bar counts it, the netlist panel lists it. */
const fallback = (run: { op_fallback?: string | null } | null | undefined) => (run?.op_fallback ? [run.op_fallback] : []);

export function App() {
  // (the run's state, not its ticks: those re-draw its clock only)
  const s = useS(useShallow((x) => ({
    // (an empty model's own lines, `model X` and `end X;`, are no content: its start card shows)
    hasItems: x.items.some((it) => it.t !== "raw" || it.line.split("\n").some((l) => l.trim() && !/^(model|end)\s+[\w.]+\s*;?$/.test(l.trim()))), sim: x.sim, tool: x.tool, selCount: x.sel.length, canUndo: x.past.length > 0, canRedo: x.future.length > 0,
    running: x.running, live: x.live, stale: x.stale, panel: x.panel, moOn: !!x.mo, moLive: moRunning(x), moPaused: !!x.mo?.paused, pace: x.pace, endless: x.endless, coupling: x.coupling, snapshots: x.snapshots, from: x.from, moMode: x.moMode, view: x.view, path: x.path, dirty: x.dirty, warnings: x.nets?.warnings, git: x.git, parents: x.parents, show3d: x.show3d, picture: x.picture, only3d: x.only3d, watch: x.watch,
  })));
  const [mode, setMode] = useState<ThemeMode>(() => initializeTheme().mode);
  const [split, setSplit] = useState(0.45);
  const [drop, setDrop] = useState<string | null>(null); // what releasing the dragged files would do

  // the menu bar's items are those of what the window holds (see build_menu)
  const menuKind = isModelicaDoc(s.path) ? "diagram" : isSymbolDoc(s.path) ? "symbol" : "schematic";
  useEffect(() => void invoke("menu_kind", { kind: menuKind }).catch(() => {}), [menuKind]);

  useEffect(() => {
    if (getCurrentWindow().label !== "main") return; // (once, not per window)
    const t = setTimeout(() => void checkForUpdate(), 4000); // a newer release on GitHub? (quietly, after startup)
    return () => clearTimeout(t);
  }, []);

  useEffect(() => {
    // files dragged in from the Finder / Explorer (Tauri's native drag & drop)
    const un = getCurrentWebview().onDragDropEvent(({ payload: p }) => {
      if (p.type === "enter") setDrop(dropAction(p.paths));
      else if (p.type === "leave") setDrop(null);
      else if (p.type === "drop") (setDrop(null), void dropFiles(p.paths));
    });
    return () => void un.then((f) => f());
  }, []);
  // (the examples by theme: [theme, [name, title][]][])
  const [examples, setExamples] = useState<[string, [string, string][]][]>([]);
  const mainRef = useRef<HTMLDivElement>(null);
  const view = viewOf(s.sim);
  const pz = view === "pz";
  const moDoc = isModelicaDoc(s.path), drawing = moDoc && s.moMode === "design";
  const showWave = (view === "plot" || pz) && !drawing; // (a diagram being drawn: the canvas alone)
  // (the plot in a window of its own: it asks for what to show; closed, the plot is here again)
  const [plotOut, setPlotOut] = useState(false);
  // (Simulate: no diagram, the plot instead; the plot in a window of its own: the diagram here)
  const simOnly = moDoc && s.moMode === "simulate" && s.view === "diagram" && !plotOut;
  // (the linear analysis in a window of its own: sent the diagram and run; closed, back here)
  const linearOut = useLinearOut(), view3dOut = useView3dOut();
  useEffect(() => useS.setState({ view3dOut }), [view3dOut]);
  // (the 3D view alone, in the diagram's place: the diagram's, not the Text view's, the icon's or Simulate's plot)
  const alone3d = moDoc && s.show3d && s.only3d && !view3dOut && s.view === "diagram" && !simOnly;
  // (3D alone: a part picked in it, its properties beside it at once)
  const partSel = useS((x) => x.sel.length === 1 && x.items[x.sel[0]]?.t === "sym");
  useEffect(() => useS.setState({ linearOut }), [linearOut]);
  // (the time cursor with the plot's window: the diagram here shows the run at the one set there, and that
  // window's follows this one's as the playback moves it. This window's is the cursor: each set there,
  // numbered, is taken and answered with the number it took last (`ack`), so that the plot window keeps
  // one of its own not yet taken over an answer to an older one, and two set at once end as one. Heard
  // from the start, before that window can set one)
  // (`epoch`: the run's state's, which clears the cursor: one set there before it is not taken here)
  const cursorOut = useRef({ a: null as number | null, ack: 0, epoch: 0, run: "" });
  useEffect(() => {
    const me = getCurrentWebviewWindow(), plot = `plot-${me.label}`, c = cursorOut.current;
    const hello = me.listen<string>("plot:hello", ({ payload }) => {
      if (payload !== plot) return;
      setPlotOut(true);
      sendPlotState(plot);
      // (a window anew: its numbers from 0 again)
      c.a = timeA(useS.getState().plot);
      c.ack = 0;
      void emitTo(plot, "plot:cursor", { t: c.a, ack: c.ack, epoch: c.epoch });
    });
    const closed = me.listen<string>("plot:closed", ({ payload }) => payload === plot && setPlotOut(false));
    const cursor = me.listen<{ t: number | null; seq: number; epoch: number }>("plot:cursor", ({ payload: p }) => {
      if (p.epoch !== c.epoch) return;
      c.ack = p.seq;
      c.a = p.t;
      setTimeA(p.t);
      void emitTo(plot, "plot:cursor", { t: p.t, ack: c.ack, epoch: c.epoch });
    });
    return () => void Promise.all([hello, closed, cursor]).then((fs) => fs.forEach((f) => f()));
  }, []);
  useEffect(() => {
    if (!plotOut) return;
    const plot = `plot-${getCurrentWebviewWindow().label}`, c = cursorOut.current;
    // (sent again when its run, the run's end or its traces change; the values it fetches itself; the
    // time cursor as it moves here)
    let last = "";
    c.run = runState(useS.getState().mo);
    // (the store as it is now, not the state handed over: a change made in a listener before this one, the cursor's
    // `at`, comes to the later listeners first, then the state from before it)
    return useS.subscribe(() => {
      const x = useS.getState();
      const key = `${x.sim?.run?.id}|${x.mo?.id}|${x.mo?.done}|${x.traces.map((t) => `${t.expr}:${t.unit}:${t.slot}`).join(",")}`;
      if (key !== last) (last = key), sendPlotState(plot);
      // (the run's state changed: it cleared the cursor, a new epoch, sent though the cursor was clear
      // before; the plot window takes it whatever it sent)
      const fresh = runState(x.mo) !== c.run;
      if (fresh) (c.run = runState(x.mo)), c.epoch++;
      if (fresh || timeA(x.plot) !== c.a) (c.a = timeA(x.plot)), void emitTo(plot, "plot:cursor", { t: c.a, ack: c.ack, epoch: c.epoch });
    });
  }, [plotOut]);

  useEffect(() => {
    if (booted) return; // StrictMode mounts twice in dev: restore/open/run exactly once
    booted = true;
    void boot(setExamples);
  }, []);

  useEffect(() => {
    // (from the schematic's menus) a block's schematic, the one above, a block symbol of this one
    const sheet = (e: Event) => void openSheet((e as CustomEvent<string>).detail);
    const up = () => void (useS.getState().parents.length && openSheet(useS.getState().parents.at(-1)!, true));
    const sym = () => void blockSymbol();
    const newSym = () => void newSymbol();
    window.addEventListener("nomospice:new-symbol", newSym);
    window.addEventListener("nomospice:sheet", sheet);
    window.addEventListener("nomospice:up", up);
    window.addEventListener("nomospice:block-symbol", sym);
    return () => (window.removeEventListener("nomospice:new-symbol", newSym), window.removeEventListener("nomospice:sheet", sheet), window.removeEventListener("nomospice:up", up), window.removeEventListener("nomospice:block-symbol", sym));
  }, []);

  useEffect(() => {
    // (the menu's; another window's switch reaches this one as a storage event)
    const toggle = () => setMode((m) => updateThemePreference(m === "dark" ? "light" : "dark").mode);
    const synced = (e: StorageEvent) => void (e.key === prefs.theme.key && setMode(initializeTheme().mode));
    window.addEventListener("nomospice:theme", toggle);
    window.addEventListener("storage", synced);
    return () => (window.removeEventListener("nomospice:theme", toggle), window.removeEventListener("storage", synced));
  }, []);

  useEffect(() => {
    const onFocus = () => refreshGit(); // commits made in a terminal
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);

  useEffect(() => {
    let on = true;
    // (a class's copy, Open class: the class, and the file it is saved into)
    void invoke<{ file: string | null; class: string; installed?: boolean } | null>("mo_origin", { path: s.path ?? "" }).catch(() => null).then((o) => {
      if (!on) return;
      const where = !o ? "" : !o.file ? " — the Fabelica library as built in (read only)" : `${/[\\/]msl[\\/]/.test(o.file) ? " — the MSL (read only)" : o.installed ? " — an installed library (read only)" : ` — in ${fileName(o.file)}`}`;
      // (Open instance: whose values it shows)
      const of = s.watch ? ` — ${s.watch.prefix.slice(0, -1)}, live` : "";
      getCurrentWindow().setTitle(`${s.dirty ? "● " : ""}${o ? o.class : fileName(s.path)}${of}${where} — fabelica`).catch(() => {});
    });
    return () => void (on = false);
  }, [s.path, s.dirty, s.watch]);

  // Live mode: re-simulate shortly after every edit (and again if edits landed during a run)
  useEffect(() => {
    if (!s.live || !s.stale || s.running || !s.hasItems) return;
    const t = setTimeout(simulate, 350);
    return () => clearTimeout(t);
  }, [s.live, s.hasItems, s.stale, s.running]);

  useEffect(() => {
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const tool = s.tool;
  const placing = (name: string) => tool.k === "place" && tool.item.t === "sym" && tool.item.sym === name;
  const hint =
    tool.k === "wire" ? "Wire: click to start / add corner · ends on pins and wires · right-click cancels · Esc done"
    : tool.k === "place" ? "Click to place · ⌃R rotate · ⌃E mirror · Esc / right-click done"
    : tool.k === "paste" ? "Click to paste · Esc / right-click cancel"
    : tool.k === "delete" ? "Click items to delete · Esc done"
    : pz ? "Poles × and zeros ○ in the s-plane: hover for f₀ and damping · root locus in the panel on the right"
    : showWave && s.sim?.run?.plot.startsWith("noise") ? "Noise spectra: Add trace → onoise_spectrum / inoise_spectrum · totals in Results"
    : showWave && s.sim?.run?.plot.startsWith("sens") ? "Sensitivities: Add trace → a part name (e.g. r1) · right-click to edit"
    : tool.k === "move" ? `Move: drag the selection off the rest (unselected wires and labels stay) · Esc / F8: drag with wires again${probeMode(s.sim) && !isModelicaDoc(s.path) ? " · click a wire or part to plot it" : ""}`
    : showWave && isModelicaDoc(s.path) ? "Click a part or connection: its variables in the Variables panel · double/right-click to edit"
    : showWave ? "Click a wire to plot V · drag wire to wire: V(a,b) · click a part to plot I · right-click to edit"
    : "Drag to move · shift-drag box select · double/right-click to edit · ⌘↵ run";

  const startSplit = (e: React.PointerEvent) => {
    const r = mainRef.current!.getBoundingClientRect(), max = Math.min(0.8, roomFor(e.currentTarget.previousElementSibling as HTMLElement) / r.height);
    const grab = e.clientY - e.currentTarget.getBoundingClientRect().top; // (where in the handle: no jump)
    drag(e, (ev) => setSplit(Math.min(max, Math.max(0.15, (ev.clientY - grab - r.top) / r.height))));
  };

  const run = s.sim?.run;
  // (the netlist's, and the run's operating point by ngspice's fallback)
  const warnings = [...(s.warnings ?? []), ...fallback(run)];
  const errors = s.sim && !s.sim.run;

  const symbolDoc = isSymbolDoc(s.path); // (a symbol holds no parts, no ground)
  return (
    <div className="flex h-full flex-col">
      <Toolbar className="gap-1 px-2">
        <span className="mr-3 font-mono text-sm font-medium tracking-tight text-text-strong">fab<span className="text-selection">elica</span></span>
        <ToolbarButton {...bar("new")} icon={<FilePlus />} onClick={() => newWindow()} />
        <ToolbarButton {...bar("open")} icon={<FolderOpen />} onClick={() => openFile()} />
        <ToolbarButton {...bar("save")} icon={<Save />} onClick={() => saveFile()} />
        <ToolbarSeparator />
        <ToolbarButton {...bar("undo")} icon={<Undo2 />} disabled={!s.canUndo} onClick={undo} />
        <ToolbarButton {...bar("redo")} icon={<Redo2 />} disabled={!s.canRedo} onClick={redo} />
        <ToolbarSeparator />
        {moDoc && (<>
          <div role="group" aria-label="Mode" className="flex rounded-control bg-surface-hover p-0.5">
            {([["design", "Design"], ["simulate", "Simulate"], ["realtime", "Real time"]] as const).map(([k, label]) => (
              <button key={k} type="button" aria-pressed={s.moMode === k} onClick={() => setMoMode(k)}
                className={cn("h-6 rounded-control px-2.5 text-xs", s.moMode === k ? "bg-surface-panel font-medium text-text-strong shadow-float" : "text-text-secondary hover:text-text-strong")}>{label}</button>
            ))}
          </div>
          <ToolbarButton label="3D view beside the diagram: the run's MultiBody bodies as they move" icon={<Box />} pressable active={s.show3d} onClick={() => useS.setState({ show3d: !s.show3d })} />
          <ToolbarButton label="Operator picture: the plant's parts, pipes and measurement lines alone, as the MTP's picture has them (VDI/VDE/NAMUR 2658-2)" icon={<MonitorCog />} pressable active={s.picture} onClick={() => useS.setState({ picture: !s.picture })} />
          <ToolbarSeparator />
        </>)}
        {(!moDoc || drawing) && (<>
          <div role="group" aria-label="View" className="flex rounded-control bg-surface-hover p-0.5">
            {([["diagram", symbolDoc ? "Symbol" : moDoc ? "Diagram" : "Schematic"], ...(symbolDoc ? [] : [["icon", moDoc ? "Icon" : "Symbol"]]), ["text", moDoc ? "Text" : "Netlist"]] as [string, string][]).map(([k, label]) => (
              <button key={k} type="button" aria-pressed={s.view === k} onClick={() => (k === "icon" && !moDoc ? void openSymbolOf() : void setView(k as "diagram" | "text" | "icon"))}
                className={cn("h-6 rounded-control px-2.5 text-xs", s.view === k ? "bg-surface-panel font-medium text-text-strong shadow-float" : "text-text-secondary hover:text-text-strong")}>{label}</button>
            ))}
          </div>
          <ToolbarSeparator />
        </>)}
        {s.moLive ? (<>
          <ToolbarButton label="Stop" icon={<Square />} onClick={moStop} className="text-status-danger">Stop</ToolbarButton>
          <ToolbarButton label={s.moPaused ? "Continue" : "Pause"} icon={s.moPaused ? <Play /> : <Pause />} onClick={() => moPause(!s.moPaused)} />
        </>) : s.running ? (
          <ToolbarButton label="Halt" icon={<Square />} onClick={() => (isModelicaDoc(s.path) ? moHalt() : invoke("halt"))} className="text-status-danger">Halt</ToolbarButton>
        ) : (
          <ToolbarButton {...bar("run")} icon={<Play />} disabled={symbolDoc} onClick={simulate} className="text-status-success">Run</ToolbarButton>
        )}
        {/* (a diagram's run being started: what the start is doing, and how far it is) */}
        <StartProgress />
        {isModelicaDoc(s.path) ? (<>
          {/* simulation pacing: simulated seconds per second */}
          <label className="flex items-center gap-1 text-2xs text-text-secondary" title="Simulation pacing: how fast simulated time runs against the clock (also while a run goes)">
            Pacing
            <select aria-label="Simulation pacing" value={s.pace} onChange={(e) => setPace(Number(e.target.value))}
              className="h-6 rounded-control border border-border-control bg-surface-panel px-1 font-mono text-2xs text-text">
              <option value={0}>off</option>
              {[...new Set([0.1, 0.5, 1, 2, 5, 10, 60, 600, s.pace])].filter((p) => p > 0).sort((a, b) => a - b).map((p) => <option key={p} value={p}>{p} ×</option>)}
            </select>
          </label>
          {s.moMode === "realtime" && (<>
          <ToolbarButton label="Couplings of a run, each on or off, side by side: fabelica's OPC UA server, its OPC UA client of a PLC, PROFINET (stations of a pn-device-sim)" icon={<Network />} pressable active={s.coupling.server || s.coupling.client || s.coupling.profinet} disabled={s.moLive}
            onClick={() => useS.setState({ dialog: { k: "coupling" } })}>{[s.coupling.server && `Server :${s.coupling.port}`, s.coupling.client && "Client", s.coupling.profinet && "PROFINET", s.coupling.mqtt && "MQTT"].filter(Boolean).join(" · ") || undefined}</ToolbarButton>
          <ToolbarButton label="Snapshot: keep the run's state now, to start a run from it" icon={<Camera />} disabled={!s.moOn} onClick={() => void moSnapshot()} />
          </>)}
          {/* (Simulate and Real time: the plot in a window of its own, the diagram where it was) */}
          {s.moMode !== "design" && (
          <ToolbarButton label="The plot in a window of its own (the diagram gets the room)" icon={<PictureInPicture2 />} pressable active={plotOut}
            onClick={() => void invoke("plot_window", { title: `${s.path ? fileName(s.path) : "fabelica"} — plot` })} />
          )}
          {/* (a snapshot starts a run of either mode: chosen where it applies) */}
          {s.moMode !== "design" && !!s.snapshots.length && (
            <select aria-label="Start a run from" title="What the next run starts from" value={s.from ?? -1} disabled={s.moLive} onChange={(e) => useS.setState({ from: Number(e.target.value) < 0 ? null : Number(e.target.value) })}
              className="h-6 max-w-40 rounded-control border border-border-control bg-surface-panel px-1 text-2xs text-text">
              <option value={-1}>from the start</option>
              {s.snapshots.map((n, k) => <option key={k} value={k}>{n.name}</option>)}
            </select>
          )}
          <MoClock />
        </>) : (<>
          <ToolbarButton {...bar("sim-command")} disabled={symbolDoc} icon={<SlidersHorizontal />} onClick={() => useS.setState({ dialog: { k: "sim" } })} />
          <ToolbarButton {...bar("live")} icon={<Zap />} pressable active={s.live} onClick={() => useS.setState({ live: !s.live })} />
        </>)}
        {(!moDoc || drawing) && (<>
        <ToolbarSeparator />
        <ToolbarButton {...bar("select")} icon={<MousePointer2 />} pressable active={tool.k === "select"} onClick={() => useS.setState({ tool: { k: "select" } })} />
        <ToolbarButton {...bar("move")} icon={<Move />} pressable active={tool.k === "move"} onClick={moveTool} />
        <ToolbarButton label={moDoc && s.view === "icon" ? "Line" : moDoc ? "Connection: from a connector over corners to a connector" : "Wire"} hotkey={bar("wire").hotkey} icon={<Spline />} pressable active={tool.k === "wire"} onClick={() => useS.setState({ tool: { k: "wire" } })} />
        {/* (an icon: its graphics drawn, their points dragged, their colors in the Properties) */}
        {moDoc && s.view === "icon" && ([["RECTANGLE", "Rectangle: drag from corner to corner", <Square key="r" />], ["CIRCLE", "Ellipse: drag from corner to corner", <Circle key="c" />], ["POLYGON", "Polygon: click its points, double-click when done", <Pentagon key="p" />], ["TEXT", "Text: drag its box", <Type key="t" />]] as const).map(([kind, label, icon]) => (
          <ToolbarButton key={kind} label={label} icon={icon} pressable active={tool.k === "shape" && tool.kind === kind} onClick={() => useS.setState({ tool: { k: "shape", kind }, sel: [] })} />
        ))}
        {!moDoc && (<>
        <ToolbarButton {...bar("ground")} disabled={symbolDoc} icon={G.gnd} pressable active={tool.k === "place" && tool.item.t === "flag" && tool.item.name === "0"} onClick={() => placeFlag("0")} />
        <ToolbarButton {...bar("label")} icon={<Tag />} onClick={() => newItem({ t: "flag", x: 0, y: 0, name: "" })} />
        <ToolbarButton {...bar("res")} disabled={symbolDoc} icon={G.res} pressable active={placing("res")} onClick={() => placeSymbol("res")} />
        <ToolbarButton {...bar("cap")} disabled={symbolDoc} icon={G.cap} pressable active={placing("cap")} onClick={() => placeSymbol("cap")} />
        <ToolbarButton {...bar("ind")} disabled={symbolDoc} icon={G.ind} pressable active={placing("ind")} onClick={() => placeSymbol("ind")} />
        <ToolbarButton {...bar("diode")} disabled={symbolDoc} icon={G.diode} pressable active={placing("diode")} onClick={() => placeSymbol("diode")} />
        <ToolbarButton {...bar("voltage")} disabled={symbolDoc} icon={G.volt} pressable active={placing("voltage")} onClick={() => placeSymbol("voltage")} />
        </>)}
        <ToolbarButton {...bar("component")} disabled={symbolDoc} icon={<Component />} onClick={() => useS.setState({ dialog: { k: "parts" } })} />
        {!moDoc && (<>
        <ToolbarSeparator />
        <ToolbarButton {...bar("comment")} icon={<Type />} onClick={() => newItem({ t: "text", x: 0, y: 0, text: "", directive: false })} />
        <ToolbarButton {...bar("directive")} disabled={symbolDoc} icon={<Code />} onClick={() => newItem({ t: "text", x: 0, y: 0, text: "", directive: true })} />
        </>)}
        {/* (a diagram: what acts on a selection, or on the part being placed, only then; their keys and the
            Edit menu always) */}
        {(!moDoc || s.selCount > 0 || tool.k === "place" || tool.k === "delete") && (<>
        <ToolbarSeparator />
        <ToolbarButton {...bar("rotate")} icon={<RotateCw />} disabled={symbolDoc} onClick={() => transform(rotate)} />
        <ToolbarButton {...bar("mirror")} icon={<FlipHorizontal2 />} disabled={symbolDoc} onClick={() => transform(mirror)} />
        <ToolbarButton {...bar("duplicate")} icon={<Copy />} disabled={s.selCount !== 1} onClick={duplicate} />
        <ToolbarButton {...bar("erase")} icon={<Scissors />} pressable active={tool.k === "delete"} onClick={() => (s.selCount ? deleteSelection() : useS.setState({ tool: { k: "delete" } }))} />
        </>)}
        </>)}
        <ToolbarSpacer />
        {/* (one way to everything: the palette; the theme and About in Settings, the menus and the palette) */}
        <button type="button" aria-label={`Search commands (${keys("⇧⌘P")})`} title="Search: every command, panel, setting and example" onClick={() => useS.setState({ dialog: { k: "palette" } })}
          className="mr-1 flex h-7 items-center gap-1.5 rounded-control border border-border-control bg-surface-panel px-2 text-xs text-text-tertiary hover:bg-surface-hover">
          <Search className="size-3.5" /><span className="font-mono text-2xs">{keys("⇧⌘P")}</span>
        </button>
        <ToolbarButton {...bar("panel")} icon={<ScrollText />} pressable active={!!s.panel} onClick={togglePanel} />
        <ToolbarButton {...bar("libraries")} icon={<Settings />} onClick={() => useS.setState({ dialog: { k: "settings" } })} />
        <ToolbarButton {...bar("manual")} icon={<BookOpen />} onClick={() => command("manual")} />
      </Toolbar>

      <AnalysisTabs />{/* outside mainRef: the splitter measures from the waveform pane's top */}
      <div ref={mainRef} className="flex min-h-0 flex-1 flex-col">
        {showWave && !simOnly && !(plotOut && s.moMode !== "design") && (
          <>
            <div style={{ height: `${(moDoc && s.moMode === "realtime" ? Math.min(split, 0.18) : split) * 100}%` }} className="min-h-0">{/* (real time: a trend above the diagram, which is what is watched and steered) */}{pz ? <PoleZero run={s.sim!.run!} /> : <Waveform key={`${mode}:${plotKind(s.sim)}`} />}</div>
            <div onPointerDown={startSplit} className="h-[5px] shrink-0 cursor-row-resize touch-none select-none border-y border-border bg-surface-panel-head hover:bg-selection/40" />
          </>
        )}
        {/* the schematic keeps a share: when the panes need more (a smaller window, the plot opening
            next to a tall panel) they give way (flex-shrink), the bottom panel first */}
        <div data-fill style={{ minHeight: `${FILL_MIN * 100}%` }} className="relative flex flex-1">
          {/* (Design: library and components; Simulate: components and their variables; Real time: the diagram whole) */}
          {/* (the 3D view alone: the diagram kept, out of sight) */}
          {moDoc && s.view === "diagram" && s.moMode !== "realtime" && !alone3d && <MoBrowser />}
          {/* (out of sight with its size kept: not refitted when it is back, its pan and zoom as they were) */}
          <div className={cn("relative min-w-0 flex-1", alone3d && "pointer-events-none invisible absolute inset-0")}>
          {/* (Simulate: the plot where the diagram was; the variables to plot are ticked in the tree) */}
          {simOnly ? (showWave ? <Waveform key={`${mode}:${plotKind(s.sim)}`} /> : (
            <div className="flex h-full items-center justify-center text-xs text-text-tertiary">Run the model ({keys("⌘↵")}): its variables then in the tree, ticked to plot.</div>
          )) : s.view === "text" ? <TextView /> : <Schematic />}
          {moDoc && s.moMode === "realtime" && s.view === "diagram" && !alone3d && <Faceplates />}
          {!s.hasItems && s.view === "diagram" && (tool.k === "select" || tool.k === "move") && (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
              <div className="pointer-events-auto max-h-full w-[520px] overflow-auto rounded-float border border-border bg-surface-panel p-4 shadow-float">
                {moDoc ? (
                  <>
                    <div className="text-sm font-medium text-text-strong">Start a diagram</div>
                    <p className="mt-1 text-xs text-text-secondary">
                      Drag parts from the Library on the left, connect their ports, set their values in Properties, then run with {keys("⌘↵")}. New here? Open a small plant that works and run it:
                    </p>
                    <button onClick={() => void openNamedExample("TankWithPlc.mo")} className="mt-2 w-full rounded-control bg-selection px-2 py-1.5 text-left text-xs font-medium text-white hover:opacity-90">Start here: a tank with pump and heater (TankWithPlc), then {keys("⌘↵")}</button>
                  </>
                ) : (
                  <>
                    <div className="text-sm font-medium text-text-strong">Start a schematic</div>
                    <p className="mt-1 text-xs text-text-secondary">
                      Place parts with <kbd>R</kbd> <kbd>C</kbd> <kbd>L</kbd> <kbd>D</kbd> <kbd>V</kbd> <kbd>G</kbd>, draw wires with <kbd>W</kbd>, add <kbd>S</kbd> a directive like <code>.tran 1m</code>, then run with {keys("⌘↵")}.
                    </p>
                  </>
                )}
                <div className="mt-3 grid grid-cols-2 gap-1.5">
                  <button onClick={() => openFile()} className="rounded-control border border-dashed border-border-control px-2 py-1.5 text-left text-xs text-text-secondary hover:bg-surface-hover">Open…</button>
                  {moDoc
                    ? <button onClick={() => void newSchematic()} className="rounded-control border border-dashed border-border-control px-2 py-1.5 text-left text-xs text-text-secondary hover:bg-surface-hover">New SPICE schematic</button>
                    : <button onClick={() => newDiagram()} className="rounded-control border border-dashed border-border-control px-2 py-1.5 text-left text-xs text-text-secondary hover:bg-surface-hover">New Modelica diagram</button>}
                  {/* (the manual, offline: where to begin, and all of it) */}
                  <button onClick={() => void invoke("open_manual", { page: "tutorial/index.html" }).catch((e) => message(String(e), { kind: "error" }))} className="rounded-control border border-border-control px-2 py-1.5 text-left text-xs text-text hover:bg-surface-hover"><BookOpen className="mr-1 inline size-3.5 align-[-2px]" />First steps: the tutorials</button>
                  <button onClick={() => command("manual")} className="rounded-control border border-border-control px-2 py-1.5 text-left text-xs text-text hover:bg-surface-hover"><BookOpen className="mr-1 inline size-3.5 align-[-2px]" />The manual (F1)</button>
                </div>
                <ExampleTree builtIn={examples} openBuiltIn={(name) => void openNamedExample(name)} openClass={(name) => void openLibExample(name)} openPath={(path) => void openFile(path)} />

              </div>
            </div>
          )}
          </div>
          {/* (the 3D view alone in Real time: the faceplates over it, as over the diagram) */}
          {/* (the 3D view in a window of its own: its place here says so, and brings it forward) */}
          {moDoc && s.show3d && !view3dOut && <div className="relative min-w-0 flex-1 border-l border-border"><View3D />{alone3d && s.moMode === "realtime" && <Faceplates />}</div>}
          {moDoc && s.show3d && view3dOut && (
            <div className="flex w-[180px] shrink-0 items-center justify-center border-l border-border px-3 text-center text-2xs text-text-tertiary">
              <p>The 3D view is in a window of its own. <button type="button" className="underline underline-offset-2 hover:text-text-strong" onClick={view3dWindow}>Bring it forward</button> (closed, it comes back here).</p>
            </div>
          )}
          {moDoc && s.view === "diagram" && s.moMode !== "realtime" && (!alone3d || partSel) && <MoInspector />}
          {moDoc && s.view === "icon" && !alone3d && <IconInspector />}
        </div>
        {/* (a Modelica run over or paused: played back, the diagram, the plot and 3D at one time) */}
        {moDoc && s.moMode !== "design" && <Playback />}
        {s.panel && <BottomPanel />}
      </div>

      <StatusBar>
        {s.parents.length > 0 && (
          <StatusSegment onClick={() => window.dispatchEvent(new Event("nomospice:up"))} title={`Back to ${s.parents.at(-1)}, which this schematic is a block of`}>
            ↑ {fileName(s.parents.at(-1)!)}
          </StatusSegment>
        )}
        <StatusSegment flex sans>{keys(hint)}</StatusSegment>
        {s.git && (
          <StatusSegment onClick={() => useS.setState({ panel: "history" })} title="Version history (git)">
            {s.git.repo ? <>⎇ {s.git.branch}{s.git.file !== "clean" && <span className={s.git.file === "modified" ? "text-status-warning" : "text-text-tertiary"}> · {s.git.file}</span>}</> : "no git"}
          </StatusSegment>
        )}
        <CursorStatus />
        <ProblemCount className="h-full border-r border-border" />
        <UpdateStatus />
        {warnings.length > 0 && (
          <StatusSegment className="text-status-warning" onClick={() => useS.setState({ panel: "netlist" })} title={warnings.join("\n")}>
            {warnings.length} warning{warnings.length > 1 ? "s" : ""}
          </StatusSegment>
        )}
        {/* (what runs, with its ring: the run while it starts, a training, a fit) */}
        <Activity />
        {!s.running && (
          <StatusSegment className={cn((errors || run?.aborted) && "text-status-danger")} onClick={() => useS.setState({ panel: "log" })}>
            {errors ? "simulation failed" : run ? `${moDoc ? "results" : run.plot}${run.aborted ? " (aborted, partial)" : ""}${s.stale ? " (stale)" : ""}` : symbolDoc ? "symbol" : "ready"}
          </StatusSegment>
        )}
      </StatusBar>
      <Boundary onReset={() => useS.setState({ dialog: null })}>
        <Dialogs />
      </Boundary>
      {drop && (
        <div className="pointer-events-none fixed inset-0 z-40 flex items-center justify-center bg-scrim">
          <div className="rounded-float border-2 border-dashed border-selection bg-surface-panel px-6 py-4 text-sm font-medium text-text-strong shadow-float">{drop}</div>
        </div>
      )}
      <ContextMenu />
    </div>
  );
}

/** One tab per analysis in the schematic (commented alternatives too); each keeps its own results,
 *  traces, zoom and cursors. "+" adds an analysis; double-click edits the tab's. */
function AnalysisTabs() {
  const items = useS((s) => s.items), tab = useS((s) => s.tab), running = useS((s) => s.running);
  const opts = analysesOf(items); // (cached per items array)
  if (!opts.length) return null;
  const cur = currentTab({ tab, items }, opts);
  const name = (k: string) => ANALYSES.find(([a]) => a === k)?.[1] ?? k;
  const more = ANALYSES.filter(([k]) => !opts.some((o) => o.kind === k));
  return (
    <div role="tablist" className="flex shrink-0 items-end gap-0.5 border-b border-border bg-surface-panel-head px-2 pt-1 text-xs">
      {opts.map((o) => (
        <div key={o.kind} className={cn("group -mb-px flex items-center rounded-t-control border", o.kind === cur ? "border-border border-b-surface-panel bg-surface-panel font-medium text-text-strong" : "border-transparent text-text-secondary hover:text-text-strong")}>
          <button
            type="button" role="tab" aria-selected={o.kind === cur} disabled={running && o.kind !== cur}
            title={`${o.line}${o.active ? "" : "\nAlternative analysis (a comment in the schematic)"}\nDouble-click to edit`}
            onClick={() => selectTab(o.kind)} onDoubleClick={() => useS.setState({ dialog: { k: "sim" } })}
            className={cn("py-1 pl-3 disabled:opacity-50", opts.length > 1 ? "pr-1" : "pr-3")}
          >
            {name(o.kind)}
          </button>
          {opts.length > 1 && (
            // (the analysis leaves the schematic; ⌘Z brings it back)
            <button type="button" disabled={running} aria-label={`Close ${name(o.kind)}`} title={`Remove this analysis from the schematic (${keys("⌘Z")} brings it back)`}
              onClick={() => closeTab(o.kind)}
              className={cn("mr-1 flex h-4 w-4 items-center justify-center rounded-control text-text-tertiary hover:bg-surface-hover hover:text-text-strong disabled:opacity-50", o.kind !== cur && "opacity-0 focus-visible:opacity-100 group-hover:opacity-100")}>
              <X className="h-3 w-3" />
            </button>
          )}
        </div>
      ))}
      {!!more.length && (
        <button type="button" disabled={running} title="Add an analysis (it gets its own result tab)" aria-label="Add an analysis" className="disabled:opacity-50 mb-0.5 rounded-control px-1.5 py-0.5 text-text-secondary hover:bg-surface-hover hover:text-text-strong"
          onClick={(e) => openMenu(e.clientX, e.clientY, more.map(([k, label]) => ({ label, run: () => useS.setState({ dialog: { k: "sim", add: k } }) })))}>
          <Plus className="h-3.5 w-3.5" />
        </button>
      )}
    </div>
  );
}

/** "Update x.y.z" when a newer release is out; click to install (or the download progress). */
function UpdateStatus() {
  const { update, busy } = useUpdate();
  if (!update) return null;
  return (
    <StatusSegment className="text-status-info" onClick={() => void installUpdate()} title={`fabelica ${update.version} is available: click to install and restart`}>
      {busy || `Update ${update.version}`}
    </StatusSegment>
  );
}

function CursorStatus() {
  const { x, y, net, probe, zoom } = useStatus();
  return (
    <>
      {probe && <StatusSegment className="text-text-strong">click: plot {probe}</StatusSegment>}
      {net && <StatusSegment className="text-text-strong">net {net}</StatusSegment>}
      <StatusSegment>{x}, {y}</StatusSegment>
      <StatusSegment>{Math.round(zoom * 100)}%</StatusSegment>
    </>
  );
}

/** A drag on a splitter handle (left button): `move` gets the pointer (captured by the handle, so
 *  none once it is unmounted) until the button is up or the gesture cancelled; then `done`. */
function drag(e: React.PointerEvent, move: (ev: PointerEvent) => void, done?: () => void) {
  if (e.button !== 0) return;
  const el = e.currentTarget as HTMLElement, id = e.pointerId;
  el.setPointerCapture(id);
  // (not a second finger's; no button held: the release went elsewhere, e.g. another window)
  const mine = (ev: PointerEvent) => ev.pointerId === id && (ev.buttons ? move(ev) : end(ev));
  const end = (ev: PointerEvent) => {
    if (ev.pointerId !== id) return;
    if (el.hasPointerCapture(id)) el.releasePointerCapture(id); // (released elsewhere: not by itself)
    el.removeEventListener("pointermove", mine);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", end);
    done?.();
  };
  el.addEventListener("pointermove", mine);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", end);
}

/** The schematic's minimum share of the area below the toolbar; the bottom panel's minimum height
 *  and default share. */
const FILL_MIN = 0.25, PANEL_MIN = 80, PANEL_SHARE = 0.32;

/** How tall pane `el` may get by dragging (so its edge stays under the pointer): its height plus the
 *  room the schematic ([data-fill]) has above its share and, for the plot, the room the bottom panel
 *  ([data-panel], which shrinks first) has above its minimum. */
const roomFor = (el: HTMLElement) => {
  const box = el.parentElement!, fill = box.querySelector<HTMLElement>(":scope > [data-fill]")!, panel = box.querySelector<HTMLElement>(":scope > [data-panel]");
  return el.offsetHeight + Math.max(0, fill.offsetHeight - FILL_MIN * box.clientHeight) + (panel && panel !== el ? Math.max(0, panel.offsetHeight - PANEL_MIN) : 0);
};

/** ngspice's .tf results (Transfer_function, output_impedance_at_V(out), v1#Input_impedance) named
 *  for what they are, with units from the statement `.tf <output> <input source>`. */
function tfName(n: string, line: string): [string, string] | null {
  const [out = "the output", src = "the input"] = tokens(line).slice(1);
  const fromI = /^i/i.test(src), toI = /^i\(/i.test(out);
  if (/^transfer_function$/i.test(n)) return [`Gain ${out}/${src}`, fromI === toI ? "" : toI ? "S" : "Ω"];
  if (/^output_impedance/i.test(n)) return [`Output resistance at ${out}`, "Ω"];
  if (/#input_impedance$/i.test(n)) return [`Input resistance at ${src}`, "Ω"];
  return null;
}

/** The document as text: a Modelica diagram's source, edited here (taken into the diagram when
 *  the view is left, the file saved or a run started); a schematic's netlist, to read. */
function TextView() {
  const { nets, mo } = useS(useShallow((s) => ({ nets: s.nets, mo: isModelicaDoc(s.path) })));
  return mo ? <MoEditor /> : <NetlistView text={nets?.text || "* The netlist: nothing to netlist yet."} />;
}

/** Simulated time as h:mm:ss.s */

/** A Modelica diagram's coupling signals: their values as the run reports them; an input is set
 *  here while it runs (the run takes it with its next step). */
/** A value typed into the Signals panel, set: only once typed (a focus that changed nothing sets no
 *  old value over the PLC's), and a number. */
function setTyped(name: string, el: HTMLInputElement) {
  const text = el.value.trim().replace(",", ".");
  if (el.dataset.typed !== "1" || !text || !Number.isFinite(Number(text))) return;
  delete el.dataset.typed;
  moSet(name, Number(text));
}

/** A log line, a traceback's `File "regler.py", line 12` in it a link: the file (beside the
 *  diagram, or where its path says) at that line in the editor (VS Code). */
function SourceLink({ line }: { line: string }) {
  const path = useS((s) => s.path);
  const m = /File "([^"<>]+)", line (\d+)/.exec(line);
  if (!m) return <>{line}</>;
  const file = /^([a-zA-Z]:)?[\\/]/.test(m[1]) ? m[1] : `${dirOf(path) ?? ""}/${m[1]}`;
  const open = () => void invoke("open_source", { path: file, line: Number(m[2]) }).catch((e) => void message(String(e), { title: "fabelica" }));
  return (
    <>
      {line.slice(0, m.index)}
      <button type="button" title="Open in the editor (VS Code)" onClick={open} className="underline underline-offset-2 hover:text-text-strong">{m[0]}</button>
      {line.slice(m.index + m[0].length)}
    </>
  );
}

/** The run's simulated time (and its overruns): its own, re-drawn with every tick. */
function MoClock() {
  const [t, overruns] = useS(useShallow((s) => [s.mo?.t, s.mo?.overruns ?? 0]));
  return t == null ? null : <span className="px-1 font-mono text-2xs text-text-secondary" title={overruns ? `${overruns} steps took longer than their paced time` : "Simulated time"}>{clock(t)}{overruns ? " !" : ""}</span>;
}

/** A signal's value: in its own unit where it has one (%, kW, m: 0.53704 m, not 537.04m),
 *  five digits, its decimals fixed by its decade (no jumping); else with SI prefixes. */
function inUnit(x: number, unit?: string) {
  if (!unit) return siFixed(x, "", 5);
  const d = Math.max(0, Math.min(6, 4 - Math.floor(Math.log10(Math.abs(x) || 1))));
  return `${x.toFixed(d)} ${unit === "degC" ? "°C" : unit}`;
}

function Signals() {
  const { sim, mo, forced } = useS(useShallow((s) => ({ sim: s.sim, mo: s.mo, forced: s.forced })));
  const live = !!mo && !mo.done && mo.id === sim?.run?.id;
  const coupling = useS((s) => s.coupling);
  // (a playback's cursor: the values then, as the diagram shows them; Set and By hand act on the run as it is)
  const cursor = useS((s) => s.at != null), run = mo?.id === sim?.run?.id ? mo?.id ?? null : null, key = sim?.signals?.map((g) => g.name).join("\n") ?? "";
  const names = useMemo(() => (key ? key.split("\n") : []), [key]);
  // (asked only while there is a cursor; its answer says which time it is of)
  const atPick = usePick(cursor ? run : null, names, false), atValues = cursor && atPick.at != null ? names.map((n) => atPick.v[n] ?? null) : null;
  // (a PEA's MTP attributes, their nodes `Filling.CommandExt`: a group of each block, folded at first, below
  // the plant's own signals)
  const [unfolded, setUnfolded] = useState<Set<string>>(new Set());
  const doc = useS((s) => s.doc);
  useEffect(() => setUnfolded(new Set()), [doc]); // (another document: its groups folded again)
  if (!sim?.signals?.length) return <div className="text-text-tertiary">No coupling signals: run a Modelica diagram that has input or output connectors.</div>;
  return (
    <table className="border-separate border-spacing-x-4">
      <thead><tr className="text-left text-text-tertiary"><th className="font-normal">Signal</th><th className="font-normal">Direction</th><th className="font-normal">Type</th><th className="font-normal">Coupled to</th><th className="w-28 text-right font-normal" title={atValues == null ? undefined : "At the playback's time (the plot's cursor A)"}>{atValues == null ? "Value" : `Value at ${runTime(atPick.at!, mo?.t ?? atPick.at!)}`}</th><th className="font-normal">Set</th><th className="font-normal" title="Forced by hand while the run goes (manual mode): the model's or the PLC's value does not count">By hand</th></tr></thead>
      <tbody>
        {(() => {
          const groups = new Map<string, number[]>(), own: number[] = [];
          sim.signals.forEach((g, k) => (g.node ? groups.set(g.node.split(".")[0], [...(groups.get(g.node.split(".")[0]) ?? []), k]) : own.push(k)));
          const toggle = (b: string) => setUnfolded((u) => { const n = new Set(u); if (!n.delete(b)) n.add(b); return n; });
          return [...own.map((k) => row(k)), ...[...groups].flatMap(([b, ks]) => [
            <tr key={`mtp ${b}`} className="text-text-secondary">
              <td colSpan={7} className="pt-1">
                <button type="button" aria-expanded={unfolded.has(b)} onClick={() => toggle(b)} title="The block's MTP attributes, the nodes a POL reads and writes">{unfolded.has(b) ? "▾" : "▸"} {b} <span className="text-text-tertiary">· MTP, {ks.length} attributes</span></button>
              </td>
            </tr>,
            ...(unfolded.has(b) ? ks.map((k) => row(k, sim.signals![k].node!.split(".")[1])) : []),
          ])];
        })()}
      </tbody>
    </table>
  );
  function row(k: number, attribute?: string) {
    const sg = sim!, g = sg.signals![k];
    // (`now`: the run's present, which Set and By hand act on; `v`: the one shown, the cursor's while there is one)
    const now = mo?.id === sg.run?.id ? mo?.values[k] : undefined, v = atValues ? atValues[k] ?? undefined : now, f = forced[g.name];
    const cell = (x: number | undefined) => (x == null ? "–" : g.boolean ? (x ? "1" : "0") : g.integer ? String(Math.round(x)) : inUnit(x, sg.units?.[g.name]));
    return (
      <tr key={g.name}>
        <td className="text-text-strong" title={attribute ? g.name : undefined}>{attribute ? <span className="pl-4">{attribute}</span> : g.name}</td>
        <td className="text-text-secondary">{g.input ? "in" : "out"}</td>
        <td className="text-text-secondary">{signalKind(g)}</td>
        <td className="text-text-tertiary">{couplingTargets(coupling, g).join(" · ") || "–"}</td>
        {/* (its digits kept, in a column of its own width: the table does not jump as a value changes) */}
        <td className={cn("w-28 text-right tabular-nums", f != null ? "text-status-warning" : "text-text-strong")} title={f != null ? (atValues ? `by hand now: ${cell(f)}` : "by hand") : undefined}>{cell(atValues ? v : f ?? v)}</td>
        <td>
          {g.input && live && (g.boolean
            ? <input type="checkbox" aria-label={`${g.name} on`} checked={!!now} onChange={(e) => moSet(g.name, e.target.checked ? 1 : 0)} />
            : <input aria-label={`Set ${g.name}`} defaultValue={now ?? 0} key={`${sg.run?.id}${now == null}`} onInput={(e) => (e.currentTarget.dataset.typed = "1")} onKeyDown={(e) => { if (e.key === "Enter") setTyped(g.name, e.currentTarget); e.stopPropagation(); }}
                onBlur={(e) => setTyped(g.name, e.currentTarget)} className="h-5 w-24 rounded-control border border-border-control bg-surface-panel px-1 text-right" />)}
        </td>
        <td>{live && <Manual conn={g.name} boolean={g.boolean} />}</td>
      </tr>
    );
  }
}

/** A Modelica run's variables, to plot by a tick: those of the part or
 *  connection selected in the diagram, or all; narrowed by a filter. */
function Variables() {
  // (the selection's names as one string: the same while it is the same)
  const { vectors, traces, sel } = useS(useShallow((s) => {
    const it = s.sel.length === 1 ? s.items[s.sel[0]] : undefined;
    return { vectors: s.sim?.run?.vectors, traces: s.traces, sel: it?.t === "sym" ? it.attrs.InstName ?? "" : it?.t === "conn" ? `${it.a} ${it.b}` : "" };
  }));
  const own = useMemo(() => (sel ? sel.split(" ") : null), [sel]);
  const [q, setQ] = useState("");
  const plotted = useMemo(() => new Set(traces.map((t) => t.expr)), [traces]);
  const shown = useMemo(() => {
    const t = q.trim().toLowerCase();
    // (a part's: its name and what is below it; a connection's: both its connectors')
    const mine = (n: string) => !own || own.some((o) => n === o || n.startsWith(`${o}.`));
    return (vectors ?? []).filter((n) => mine(n) && (!t || n.toLowerCase().includes(t)));
  }, [vectors, own, q]);
  if (!vectors) return <div className="text-text-tertiary">No results yet: run the diagram.</div>;
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-2">
        <input aria-label="Filter variables" placeholder="Filter …" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.stopPropagation()} spellCheck={false}
          className="h-5 w-56 rounded-control border border-border-control bg-surface-panel px-1" />
        <span className="text-text-tertiary">{own ? `${own.join(", ")}: ` : ""}{shown.length} of {vectors.length} variables{own ? " · click the empty canvas for all" : " · select a part or a connection for its own"}</span>
      </div>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-x-4">
        {shown.slice(0, 400).map((n) => (
          <label key={n} className="flex items-center gap-1.5 truncate">
            <input type="checkbox" checked={plotted.has(n)} onChange={(e) => (e.target.checked ? void addTrace(n, n, useS.getState().sim?.units?.[n] ?? "") : removeTrace(n))} />
            <span className={plotted.has(n) ? "text-text-strong" : "text-text-secondary"}>{n}</span>
          </label>
        ))}
      </div>
      {shown.length > 400 && <div className="text-text-tertiary">… {shown.length - 400} more: narrow the filter</div>}
    </div>
  );
}

function BottomPanel() {
  const { panel, sim, nets, linearOut } = useS(useShallow((s) => ({ panel: s.panel, sim: s.sim, nets: s.nets, linearOut: s.linearOut })));
  // (Real time: the diagram is what is watched and steered; the panel lower)
  const realtime = useS((s) => s.moMode === "realtime" && isModelicaDoc(s.path));
  const [simulated, setSimulated] = useState(false);
  const isOpPlot = !!sim?.run?.plot.startsWith("op");
  const phasors = !!sim?.run?.plot.startsWith("ac"); // a table from .ac means one frequency: phasors
  // (the model subcircuits of the run, an op-amp's XU1, and the run's own nets, which stay rows even
  // when a label reads like one's insides, X1.OUT)
  const [models, ownNets] = useMemo(() => {
    const nl = sim?.netlist;
    return [new Set((nl?.insts ?? []).filter((_, i) => modelSub(nl, i)).map((x) => x.toLowerCase())), new Set((nl?.nets ?? []).flat().map((n) => n.toLowerCase()))];
  }, [sim]);
  // .tf: its statement (output, input source) names the results (only that line: no re-render per edit)
  // (the line that ran, from the deck: an edit since does not relabel these numbers)
  const tf = useMemo(() => (sim?.run?.plot.startsWith("tf") ? /^[ \t]*(\.tf[ \t].*)$/im.exec(sim.simulated)?.[1].trim() ?? ".tf" : null), [sim]);
  const problems = useProblems().length;
  // (the tabs whose work runs: a ring on their label)
  const working = useActivity((a) => a.tasks), busyTabs = Object.values(working).map((t) => t.panel);
  // (in groups: output; a run's values; verification; analyses; the SPICE netlist and results; history;
  // each only where the document and the run can use it)
  const mo = isModelicaDoc(useS.getState().path);
  // (subscribed: a link placed or deleted shows or hides the Loop plan tab at once)
  const hasLink = useS((s) => s.items.some(isLink));
  type Tab = [typeof panel, string];
  const groups: Tab[][] = [
    [["log", "Log"] as Tab, ...(mo ? [["problems", problems ? `Problems ${problems}` : "Problems"] as Tab] : [])],
    [...(sim?.run && mo ? [["variables", "Variables"] as Tab] : []), ...(sim?.signals?.length ? [["signals", "Signals"] as Tab] : [])],
    mo ? [["requirements", "Requirements"], ["tests", "Tests"]] as Tab[] : [],
    mo ? [["linear", "Linear analysis"], ["ident", "Identification"], ["learn", "Learn"], ["apc", "APC"]] as Tab[] : [],
    // (design levels, fabelica#43: where the diagram has an output link)
    mo && hasLink ? [["plan", "Loop plan"]] as Tab[] : [],
    mo ? [] : [["netlist", "Netlist"] as Tab, ...(sim?.run?.op.length ? [["op", isOpPlot ? "Operating point" : phasors ? "Phasors" : "Results"] as Tab] : [])],
    [["history", "History"]] as Tab[],
  ].filter((g) => g.length);
  // its share of the area (it scales with the window, like the plot's split): dragged at the top
  // edge, kept across sessions
  const [share, setShare] = useState(() => {
    const v = prefs.panelShare.get();
    return v > 0 && v < 1 ? v : PANEL_SHARE; // (more than fits: the panel gives way)
  });
  const ref = useRef<HTMLDivElement>(null);
  const resize = (e: React.PointerEvent) => {
    const el = ref.current!, room = el.parentElement!.clientHeight, bottom = el.getBoundingClientRect().bottom, max = roomFor(el);
    const grab = e.clientY - (bottom - el.offsetHeight); // (where in the handle: no jump)
    let f = 0;
    drag(e, (ev) => setShare((f = Math.max(PANEL_MIN, Math.min(max, bottom - ev.clientY + grab)) / room)),
      () => f && prefs.panelShare.set(f));
  };
  return (
    <div ref={ref} data-panel style={{ height: `${(realtime && panel !== "linear" && panel !== "ident" && panel !== "learn" && panel !== "apc" && panel !== "tests" && panel !== "requirements" ? Math.min(share, 0.2) : share) * 100}%`, minHeight: PANEL_MIN }} className="flex shrink-[1000] flex-col border-t border-border bg-surface-panel">
      <div onPointerDown={resize} onDoubleClick={() => (setShare(PANEL_SHARE), prefs.panelShare.clear())} title="Drag to resize · double-click: default height"
        className="relative z-10 -mt-[3px] h-[5px] shrink-0 cursor-row-resize touch-none select-none hover:bg-selection/40" />
      <div className="flex h-[26px] shrink-0 items-center border-b border-border bg-surface-panel-head px-1">
        {groups.map((g, gi) => (
          <Fragment key={gi}>
            {gi > 0 && <span aria-hidden="true" className="mx-1 h-3.5 w-px bg-border" />}
            {g.map(([k, label]) => (
              <button key={k} onClick={() => useS.setState({ panel: k })}
                className={cn("flex h-full items-center gap-1.5 border-b-2 px-3 text-xs", panel === k ? "border-selection text-text-strong" : "border-transparent text-text-secondary hover:text-text-strong")}>
                {label}
                {busyTabs.includes(k!) && <Spinner className="text-status-info" />}
              </button>
            ))}
          </Fragment>
        ))}
        <button type="button" aria-label="Close the panel" title={`Close (${keys("⌘L")} opens it again)`} onClick={togglePanel}
          className="ml-auto flex h-5 w-5 items-center justify-center rounded-control text-text-tertiary hover:bg-surface-hover hover:text-text-strong">
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
      <div data-selectable className="min-h-0 flex-1 overflow-auto p-2 font-mono text-xs leading-[18px] select-text">
        {panel === "log" && <CheckLog />}
        {panel === "log" && (sim?.log.length
          ? logRuns(sim.log).map(([i, n]) => (n > 1
            // (three or more warnings of one code in a row: one line, opened to show them)
            ? <details key={i}><summary className="cursor-pointer text-status-warning">{sim.log[i].match(/^warning\[[A-Z]+\d+\]/)?.[0]} × {n}: {sim.log[i].replace(/^warning\[[A-Z]+\d+\]:\s*/, "").slice(0, 110)} …</summary>
                {sim.log.slice(i, i + n).map((l, k) => <div key={k} className="whitespace-pre-wrap pl-4 text-status-warning"><SourceLink line={l} /></div>)}</details>
            : <div key={i} className={cn("whitespace-pre-wrap", /^warning\[[A-Z]+\d+\]/.test(sim.log[i]) ? "text-status-warning" : /error|fatal|singular/i.test(sim.log[i]) ? "text-status-danger" : /warning/i.test(sim.log[i]) ? "text-status-warning" : "text-text-secondary")}><SourceLink line={sim.log[i]} /></div>))
          : <div className="text-text-tertiary">No simulation output yet.</div>)}
        {panel === "problems" && <ProblemsPanel />}
        {panel === "history" && <History />}
        {panel === "signals" && <Signals />}
        {panel === "variables" && <Variables />}
        {panel === "linear" && (linearOut ? (
          <p className="font-sans text-text-secondary">The linear analysis is in a window of its own. <button type="button" className="underline underline-offset-2 hover:text-text-strong" onClick={() => void invoke("linear_window", { title: "" })}>Bring it forward</button> (closed, it comes back here).</p>
        ) : <LinearPanel />)}
        {panel === "ident" && <IdentPanel />}
        {panel === "learn" && <LearnPanel />}
        {panel === "tests" && <TestsPanel />}
        {panel === "requirements" && <RequirementsPanel />}
        {panel === "plan" && <LoopPlanPanel />}
        {panel === "apc" && <ApcPanel />}
        {panel === "netlist" && (
          <>
            {[...(nets?.warnings ?? []), ...fallback(sim?.run)].map((w, i) => <div key={i} className="text-status-warning">⚠ {w}</div>)}
            {sim?.simulated && (
              <label className="mb-1 flex items-center gap-1.5 font-sans text-2xs text-text-tertiary">
                {/* blur: a label click focuses the box on Windows/Linux and Space would re-toggle it */}
                <input type="checkbox" checked={simulated} onChange={(e) => (setSimulated(e.target.checked), e.target.blur())} />
                as simulated (current sensors, inlined includes: the log's line numbers refer to this)
              </label>
            )}
            <pre className="text-text">{simulated && sim?.simulated ? sim.simulated : nets?.text ?? ""}</pre>
          </>
        )}
        {panel === "op" && <Measurements xUnit="" />}
        {panel === "op" && sim?.run?.notes?.map((n) => (
          <p key={n} className="mb-1 max-w-[70ch] font-sans text-2xs text-status-warning">{n.replace(/^Warning: /, "")}</p>
        ))}
        {panel === "op" && tf && (
          <p className="mb-1 max-w-[70ch] font-sans text-2xs text-text-tertiary">
            Small-signal DC transfer (.tf): the circuit linearised at its operating point. The gain is how much the output changes per unit change of the input source; the output resistance is what a load at the output sees, the input resistance what the input source sees. No frequency dependence (capacitors open, inductors shorted): for that, use .ac.
          </p>
        )}
        {panel === "op" && (
          <table className="w-auto">
            <tbody>
              {sim?.run?.op.map(([full, v, im, unit0]) => {
                // ngspice's vector type gives the unit; @dev[...] and the like stay as written
                // (a .step run: `out [R=1k]`, named as without its step, the step after it)
                const [, n, step] = /^(.*?)( \[[^\]]*\])?$/.exec(full)!;
                // (in the operating point or its phasors, not the insides of nomospice's own op-amp or
                // gate, `xu1.mid`, `b.xu1.b3#branch`, `@q.xu1.q1[ic]`; a block's nets are the user's, so
                // is a label with a dot, 3.3V; a .tf's or .sens's rows were asked for by name)
                // ponytail: a model in a block (x1.xu1.mid) still listed: its model is in the block's sheet
                const inside = (isOpPlot || phasors) && !ownNets.has(n.toLowerCase()) && /^@?(?:[a-z]\.)?(x[^.]+)\./i.exec(n);
                if (inside && models.has(inside[1].toLowerCase())) return null;
                const named = tf && tfName(n, tf);
                const unit = named ? named[1] : unit0;
                const name = (named ? named[0] : !isOpPlot && !phasors ? n : unit === "A" && n.endsWith("#branch") ? `I(${((b) => nets?.insts.find((x) => x.toLowerCase() === b) ?? b)(n.replace("#branch", ""))})` /* a source's, as drawn */ : unit === "V" && !/[@(]/.test(n) ? `V(${n})` : n) + (step ?? "");
                return (
                  <tr key={full}>
                    <td className="pr-6 text-text-secondary">{name}</td>
                    <td className="text-right text-text-strong">{phasors ? (n === "frequency" ? si(v, "Hz") : polar(v, im, unit)) : `${si(v, unit, 5)}${im ? ` ${im < 0 ? "−" : "+"} j${si(Math.abs(im), unit, 5)}` : ""}`}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}
