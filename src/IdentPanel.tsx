// The bottom panel's Identification tab: the diagram's parameters marked to estimate (≈ in a
// part's Properties) fitted to measured data. The data: a CSV file, or a run of this window (a
// twin's, saved as CSV for the diagram to be fitted). Its columns go to the diagram's inputs and
// outputs by their names; the fit simulates the diagram with the data's inputs and moves the
// parameters until its outputs agree best; Apply writes the estimates into the parts.
import { useEffect, useRef } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { open, save } from "@tauri-apps/plugin-dialog";
import { applyView, commit, dirOf, fileName, useS } from "./store";
import { defOf, editMo, splitMods } from "./geom";
import { isDelay, parseEstimate, toNumber } from "./estimate";
import { Chart } from "./LinearPanel";
import { setTask } from "./activity";
import { useSize } from "./lib/useSize";
import type { Item } from "./types";
import { cn } from "@/lib/utils";

type Data = { source: string; columns: string[]; t: number[]; values: number[][] };
type Fitted = { names: string[]; starts: number[]; values: number[]; ci: number[]; at_bound: boolean[]; at_floor: boolean[]; t: number[]; outputs: string[]; measured: number[][]; before: number[][]; after: number[][]; fit_before: number[]; fit_after: number[]; iterations: number; runs: number; seconds: number };

/** The tab's state, kept while other tabs are shown: the data, the columns mapped, the fit (a scene sets its data). */
export const useIdent = create<{ data: Data | null; map: Record<string, string>; atRest: boolean; busy: string; error: string; fitted: Fitted | null; fittedOn: Item[] | null; signals: [string, boolean][]; doc: number }>(() => ({
  data: null, map: {}, atRest: false, busy: "", error: "", fitted: null, fittedOn: null, signals: [], doc: -1,
}));

const BTN = "h-6 rounded-control border border-border-control bg-surface-panel px-2 text-2xs text-text hover:bg-surface-hover disabled:opacity-40";
const HEAD = "mb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase";
const fmt = (v: number, d = 4) => (!Number.isFinite(v) ? "–" : v !== 0 && (Math.abs(v) < 1e-3 || Math.abs(v) >= 1e5) ? v.toExponential(d - 1) : String(Number(v.toPrecision(d))));

/** The parameters marked to estimate: `inst.param`, where they start (their values now), their
 *  bounds, whether a dead time. */
function unknownsOf(items: Item[], lib: ReturnType<typeof useS.getState>["lib"]) {
  return items.flatMap((it, idx) => {
    if (it.t !== "sym" || !it.attrs.Estimate) return [];
    const params = defOf(lib, it)?.params ?? [];
    const { vals } = splitMods(params, it.attrs.Modifiers ?? "");
    return [...parseEstimate(it.attrs.Estimate)].map(([p, b]) => ({
      name: `${it.attrs.InstName}.${p}`, param: p, idx, start: toNumber(vals[p] || params.find((q) => q[0] === p)?.[1]), min: b.min, max: b.max, delay: isDelay(it.sym, p),
      listed: params.some((q) => q[0] === p),
    }));
  });
}

/** The window's fit going: its number, by which the backend stops it (none: 0). */
let fitting = 0;

/** The window's fit stopped at its next run (also before it began); not busy any more at once. */
function stopFit() {
  const n = fitting;
  fitting = 0;
  useIdent.setState({ busy: "" });
  if (n) void invoke("ident_stop", { fit: n });
}
// (its fit as what runs: a ring on the tab, a line in the status bar's list)
useIdent.subscribe((i) => setTask("ident", i.busy ? { label: "Identification", detail: i.busy, panel: "ident", stop: stopFit } : null));
// (another document: its fit stopped, whichever tab is shown)
useS.subscribe((s, was) => void (s.doc !== was.doc && fitting && stopFit()));

/** The data's columns to the diagram's signals of the same names (a signal of none: its start value, an output of none: not compared). */
const autoMap = (data: Data, signals: [string, boolean][]) => Object.fromEntries(signals.map(([n]) => [n, data.columns.includes(n) ? n : ""]));

export function IdentPanel() {
  // (the diagram's parts: in the Icon view its stash, the store's items then the icon's graphics)
  const items = useS((s) => (s.view === "icon" && s.icon ? s.icon.stash.items : s.items)), path = useS((s) => s.path), lib = useS((s) => s.lib), run = useS((s) => s.sim?.run);
  const { data, map, atRest, busy, error, fitted, fittedOn, signals } = useIdent();
  const area = useRef<HTMLDivElement>(null), size = useSize(area);
  // (the diagram's signals; the columns mapped again as they change, a choice made kept)
  const view = useS((s) => s.view);
  useEffect(() => {
    let on = true;
    void invoke<[string, boolean][]>("ident_signals", { items }).then((s) => {
      if (!on) return;
      const { data, map } = useIdent.getState();
      const error = useIdent.getState().error.startsWith("The diagram's signals") ? "" : useIdent.getState().error;
      useIdent.setState({ signals: s, error, map: data ? Object.fromEntries(s.map(([n]) => [n, n in map ? map[n] : data.columns.includes(n) ? n : ""])) : {} });
    }, (e) => on && useIdent.setState({ signals: [], map: {}, error: `The diagram's signals: ${e}` }));
    return () => void (on = false);
  }, [items, view]);
  // (another document: the last one's fit is not its; the data stays, a twin's for the model;
  // another tab shown meanwhile, the fit stays)
  const doc = useS((s) => s.doc);
  useEffect(() => {
    if (useIdent.getState().doc === doc) return;
    useIdent.setState({ fitted: null, error: "", doc });
  }, [doc]);
  const going = useS((s) => !!s.mo && !s.mo.done);
  const unknowns = unknownsOf(items, lib);
  const names = signals.map((s) => s[0]);
  const take = (d: Data) => useIdent.setState({ data: d, map: autoMap(d, signals), fitted: null, error: "" });

  const loadCsv = async () => {
    const p = await open({ filters: [{ name: "Measured data", extensions: ["csv", "txt"] }] });
    if (typeof p !== "string") return;
    await invoke<Data>("ident_csv", { path: p }).then(take, (e) => useIdent.setState({ error: String(e) }));
  };
  const fromRun = () => run && void invoke<Data>("ident_run_data", { id: run.id, names }).then(take, (e) => useIdent.setState({ error: String(e) }));
  const saveRun = async () => {
    if (!run) return;
    const p = await save({ defaultPath: `${fileName(path).replace(/\.mo$/i, "")}-run.csv`, filters: [{ name: "CSV", extensions: ["csv"] }] });
    if (p) await invoke("ident_save_csv", { id: run.id, names, path: p }).catch((e) => useIdent.setState({ error: String(e) }));
  };
  const fit = async () => {
    if (!data || useIdent.getState().busy) return;
    // (busy at once: a second click starts no second fit; stopped since, another fit's busy kept;
    // a number unique across windows, the backend's stops being all windows')
    const me = (fitting = 1 + Math.floor(Math.random() * 2 ** 52));
    useIdent.setState({ busy: "starting", error: "", fitted: null });
    try {
      await fitNow(data, me);
    } catch (e) {
      if (me === fitting) useIdent.setState({ error: e instanceof Error ? e.message : String(e) });
    } finally {
      if (me === fitting) (fitting = 0), useIdent.setState({ busy: "" });
    }
  };
  const fitNow = async (data: Data, me: number) => {
    // (the Text view's edits taken first, the Icon view left: the fit is of the diagram as it is
    // now, its signals as they are now; a text that does not parse: said)
    // (another document opened meanwhile, or other data loaded: the result is not theirs)
    // (stopped since: neither its words nor its result)
    const doc = useS.getState().doc, mine = () => fitting === me && useS.getState().doc === doc && useIdent.getState().data === data;
    if (useS.getState().view !== "diagram") await applyView();
    const { items, lib, path, libraries } = useS.getState(), unknowns = unknownsOf(items, lib);
    // (the Text view's text as fitted: as written there, not as the diagram would write it)
    const text0 = useS.getState().view === "text" ? useS.getState().text : null;
    if (!mine()) return;
    const signals = await invoke<[string, boolean][]>("ident_signals", { items }).catch((e) => (useIdent.setState({ error: `The diagram's signals: ${e}` }), null));
    if (!signals) throw new Error(useIdent.getState().error);
    const map = Object.fromEntries(signals.map(([n]) => [n, n in useIdent.getState().map ? useIdent.getState().map[n] : data.columns.includes(n) ? n : ""]));
    // (a value no number, a bound missing: said by name, not by a failed call)
    const odd = unknowns.find((u) => !u.listed);
    if (odd) throw new Error(`${odd.name}: not one of its class's parameters as its Properties list them: estimated, it could not be written back`);
    const bad = unknowns.find((u) => ![u.start, u.min, u.max].every(Number.isFinite));
    if (bad) throw new Error(`${bad.name}: ${Number.isFinite(bad.start) ? "its bounds are not both numbers" : "its value is no number"}: it is where the estimate starts, between its bounds (≈ in its Properties)`);
    const off = await getCurrentWebviewWindow().listen<string>("ident:say", ({ payload }) => mine() && useIdent.setState({ busy: payload }));
    const ask = {
      unknowns: unknowns.map(({ name, start, min, max, delay }) => ({ name, start, min, max, delay })),
      inputs: signals.filter(([n, input]) => input && map[n]).map(([n]) => [n, map[n]]),
      outputs: signals.filter(([n, input]) => !input && map[n]).map(([n]) => [n, map[n]]),
      at_rest: atRest,
    };
    try {
      if (!mine()) return;
      const f = await invoke<Fitted>("ident_fit", { items, dir: dirOf(path), libraries, data, ask, fit: me });
      if (!mine()) return;
      // (the diagram edited during the fit, in the Text view too: the result is not of this one)
      const now = useS.getState();
      const edited = (now.view === "icon" && now.icon ? now.icon.stash.items : now.items) !== items || (now.view === "text" && now.text !== (text0 ?? (await invoke<string>("mo_text", { items }).catch(() => null))));
      if (edited) throw new Error("The diagram was edited during the fit: its estimates are of the diagram as it was. Fit again.");
      // (the diagram fitted kept: edited since, its estimates are not applied)
      if (mine()) useIdent.setState({ fitted: f, fittedOn: items });
    } catch (e) {
      if (mine()) throw e;
    } finally {
      off();
    }
  };
  // (the estimates into the parts' modifiers: one change, undone by ⌘Z; to six digits, within
  // the bounds as written, so the next fit starts inside them)
  const apply = () => applyNow().catch((e) => useIdent.setState({ error: e instanceof Error ? e.message : String(e) }));
  const applyNow = async () => {
    if (!fitted) return;
    useIdent.setState({ error: "" });
    const text = useS.getState().view === "text";
    if (useS.getState().view !== "diagram") await applyView();
    const { items, lib } = useS.getState(), unknowns = unknownsOf(items, lib);
    if (items !== useIdent.getState().fittedOn) return useIdent.setState({ error: "The diagram was edited since the fit: its estimates are of the diagram as it was. Fit again to apply them." });
    let next = items;
    const gone: string[] = [];
    for (const [k, name] of fitted.names.entries()) {
      const u = unknowns.find((x) => x.name === name);
      const it = u && next[u.idx];
      if (!u || it?.t !== "sym") {
        gone.push(name);
        continue;
      }
      const params = defOf(lib, it)?.params ?? [];
      const { vals, rest } = splitMods(params, it.attrs.Modifiers ?? "");
      // (bounds not both numbers, written by hand: unclamped on that side)
      const v = Math.min(Math.max(Number(fitted.values[k].toPrecision(6)), Number.isFinite(u.min) ? u.min : -Infinity), Number.isFinite(u.max) ? u.max : Infinity);
      const out = editMo(next, it, it.attrs.InstName ?? "", params, { ...vals, [u.param]: String(v) }, rest);
      if (typeof out === "string") return useIdent.setState({ error: out });
      next = out;
    }
    // (a part renamed or a mark taken away since: said, and nothing applied, not the others either)
    if (gone.length) return useIdent.setState({ error: `${gone.join(", ")}: no such parameter marked ≈ now: nothing applied, fit again` });
    if (next === items) return;
    commit(next, []);
    // (in the Text view: its text as the diagram now is, else leaving it would take the old back)
    if (text) useS.setState({ text: await invoke<string>("mo_text", { items: next }) });
  };

  const sel = (n: string, input: boolean) => (
    <label key={n} className="flex items-center gap-1.5">
      <span className={cn("w-3 shrink-0 text-center font-mono text-2xs", input ? "text-[var(--series-2)]" : "text-[var(--series-3)]")}>{input ? "u" : "y"}</span>
      <span className="min-w-0 flex-1 truncate font-mono">{n}</span>
      <select aria-label={`${n}: its column`} value={map[n] ?? ""} disabled={!!busy} onChange={(e) => useIdent.setState({ map: { ...map, [n]: e.target.value }, fitted: null })}
        className="h-6 max-w-[9rem] rounded-control border border-border-control bg-surface-panel px-1 font-mono text-2xs text-text">
        <option value="">{input ? "its start value" : "not compared"}</option>
        {data?.columns.map((c) => <option key={c} value={c}>{c}</option>)}
      </select>
    </label>
  );
  const ready = !!data && unknowns.length > 0 && signals.some(([n, input]) => !input && map[n]) && !busy;
  return (
    <div className="flex h-full min-h-0 gap-3 font-sans text-xs">
      <div className="flex w-[19rem] shrink-0 flex-col gap-3 overflow-auto pr-3">
        <div>
          <div className={HEAD}>Measured data</div>
          <div className="flex flex-wrap gap-1">
            <button type="button" className={BTN} disabled={!!busy} onClick={() => void loadCsv()} title="A CSV file: a time column and one per signal, by the signals' names">Load CSV…</button>
            <button type="button" className={BTN} disabled={!run || going || !!busy || !names.length} onClick={fromRun} title={going ? "Stop the run first" : "This window's last run: its signals as measured data"}>This run</button>
            <button type="button" className={BTN} disabled={!run || going || !names.length} onClick={() => void saveRun()} title={going ? "Stop the run first" : "This window's last run as a CSV file: a twin's run, the data another diagram is fitted to"}>Save this run as CSV…</button>
          </div>
          <div className="mt-1 text-2xs text-text-tertiary">{data ? `${data.source} · ${data.t.length} samples · ${fmt(data.t[0])} … ${fmt(data.t[data.t.length - 1])} s · ${data.columns.length} columns` : "none yet"}</div>
        </div>
        <div>
          <div className={HEAD}>Signals and columns</div>
          {signals.length ? signals.map(([n, input]) => sel(n, input)) : <p className="text-2xs text-text-tertiary">The diagram has no input or output connectors: place a RealInput for what drives the plant, a RealOutput for what is measured.</p>}
        </div>
        <div>
          <div className={HEAD}>To estimate</div>
          {unknowns.length ? unknowns.map((u) => (
            <div key={u.name} className="flex items-baseline gap-1.5 font-mono">
              <span className="text-selection">≈</span>
              <span className="min-w-0 flex-1 truncate">{u.name}</span>
              <span className="text-2xs text-text-tertiary">{fmt(u.min)} … {fmt(u.max)}{u.delay ? " · dead time" : ""}</span>
            </div>
          )) : <p className="text-2xs leading-relaxed text-text-tertiary">Mark a part's parameter with ≈ in its Properties: it is estimated between the bounds given there, from its value now.</p>}
        </div>
        <label className="flex items-center gap-1.5"><input type="checkbox" checked={atRest} disabled={!!busy} onChange={(e) => useIdent.setState({ atRest: e.target.checked, fitted: null })} /> at rest at the first sample (else its start values)</label>
        <div className="flex items-center gap-2">
          {busy
            ? <button type="button" onClick={stopFit} className="h-7 rounded-control border border-border-control bg-surface-panel px-3 text-xs font-medium text-text hover:bg-surface-hover">Stop</button>
            : <button type="button" disabled={!ready} onClick={() => void fit()} className="h-7 rounded-control bg-selection px-3 text-xs font-medium text-white disabled:opacity-40">Fit</button>}
          {busy && <span className="text-2xs text-text-tertiary">{busy} …</span>}
        </div>
        {error && <div className="text-2xs whitespace-pre-wrap text-status-danger">{error}</div>}
      </div>
      <div ref={area} className="flex min-w-0 flex-1 flex-col gap-2 overflow-auto">
        {!fitted && <p className="text-text-tertiary">{data ? "Fit: the diagram is simulated with the data's inputs, its marked parameters moved until its outputs agree best with the data's." : "Load measured data, mark the parameters to estimate (≈ in a part's Properties), then Fit."}</p>}
        {fitted && (
          <>
            <table className="w-full max-w-[44rem] border-collapse font-mono text-2xs">
              <thead><tr className="text-left text-text-tertiary"><th className="py-0.5 font-normal">parameter</th><th className="py-0.5 font-normal">from</th><th className="py-0.5 font-normal">estimate</th><th className="py-0.5 font-normal">± 95 %</th></tr></thead>
              <tbody>
                {fitted.names.map((n, k) => (
                  <tr key={n}><td className="py-0.5">{n}</td><td className="py-0.5 text-text-tertiary">{fmt(fitted.starts[k])}</td><td className="py-0.5 font-medium text-text-strong">{fmt(fitted.values[k])}</td><td className="py-0.5 text-text-tertiary">{fitted.at_floor[k] ? "at a sample's time" : fitted.at_bound[k] ? "at its bound" : fitted.ci[k] == null || !Number.isFinite(fitted.ci[k]) ? "not determined" : fmt(fitted.ci[k], 2)}</td></tr>
                ))}
              </tbody>
            </table>
            <div className="flex flex-wrap items-center gap-3">
              <button type="button" disabled={items !== fittedOn} onClick={() => void apply()} title={items !== fittedOn ? "The diagram was edited since the fit (or the estimates applied): fit again" : undefined} className="h-7 rounded-control bg-selection px-3 text-xs font-medium text-white disabled:opacity-40">Apply to the diagram</button>
              <span className="text-2xs text-text-tertiary">{fitted.iterations} iterations, {fitted.runs} runs, {fmt(fitted.seconds, 2)} s · ⌘Z undoes Apply</span>
            </div>
            {fitted.outputs.map((o, j) => (
              <div key={o}>
                <div className="flex flex-wrap gap-3 text-2xs text-text-secondary">
                  <span className="font-mono text-text-strong">{o}</span>
                  <span>fit {fmt(fitted.fit_before[j], 3)} % → <b className="text-text-strong">{fmt(fitted.fit_after[j], 3)} %</b></span>
                  <span style={{ color: "var(--series-1)" }}>— measured</span>
                  <span style={{ color: "var(--series-2)" }}>- - before</span>
                  <span style={{ color: "var(--series-3)" }}>— after</span>
                </div>
                <Chart w={Math.max(320, size.w - 12)} h={150} xLabel="t in s" yLabel={o}
                  curves={[{ k: 0, x: fitted.t, y: fitted.measured[j] }, { k: 1, x: fitted.t, y: fitted.before[j], dash: true }, { k: 2, x: fitted.t, y: fitted.after[j] }]} />
              </div>
            ))}
          </>
        )}
      </div>
    </div>
  );
}
