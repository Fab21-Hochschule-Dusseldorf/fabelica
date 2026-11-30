// The operator station of an APC process (`fabelica --apc plant.apc`): its OPC UA server read every
// second, its state, each controlled variable (measured, the model's, the offset, set point, limits,
// the prediction at the horizon) and manipulated variable (its value, next move, limits) with their
// trends; On, the set points and the limits written back. An APC file can also be run here, as a
// process of this PC's: its lines shown, its server connected to once it names it.
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { cn } from "@/lib/utils";
import { setTask } from "./activity";

const fmt = (v: number | undefined) => (v == null || !Number.isFinite(v) ? "–" : Math.abs(v) >= 1e9 ? "∞" : String(Number(v.toPrecision(4))));
const KEEP = 600; // (ten minutes of trend at a read a second)
let joined = 0; // (the APC process started here that the panel has connected to, once: its id)

/** The APC process as what runs (a ring on the tab, a line in the status bar's list): watched
 *  from its start, or from the tab seeing it run, until it ends, whichever tab is shown. */
let watching = false;
function watchApc() {
  if (watching) return;
  watching = true;
  const tick = async () => {
    const p = await invoke<[number, boolean, string[]]>("apc_log").catch(() => null);
    const runs = !!p?.[1];
    setTask("apc", runs ? { label: "APC", detail: p![2].at(-1) ?? "running", panel: "apc", stop: () => void invoke("apc_stop") } : null);
    if (runs) window.setTimeout(tick, 1000);
    else watching = false;
  };
  void tick();
}

/** A value an operator sets: written on Enter or when the field is left. */
function Setting({ value, write }: { value: number | undefined; write: (v: number) => void }) {
  const [text, setText] = useState<string | null>(null);
  const done = () => {
    const v = Number(text);
    if (text != null && text.trim() !== "" && Number.isFinite(v)) write(v);
    setText(null);
  };
  return <input value={text ?? fmt(value)} onChange={(e) => setText(e.target.value)} onBlur={done} onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
    className="h-5 w-16 rounded-control border border-border-control bg-surface-panel px-1 text-right font-mono text-2xs" />;
}

/** A trend: its lines over the last readings, the first solid, the rest dashed. */
function Trend({ lines }: { lines: number[][] }) {
  const all = lines.flat().filter((v) => Number.isFinite(v) && Math.abs(v) < 1e9);
  if (!all.length) return null;
  const [lo, hi] = [Math.min(...all), Math.max(...all)], span = hi - lo || 1, n = Math.max(...lines.map((l) => l.length));
  const pts = (l: number[]) => l.map((v, k) => `${(k / Math.max(n - 1, 1)) * 160},${28 - ((v - lo) / span) * 26}`).join(" ");
  return (
    <svg width={160} height={30} className="block">
      {lines.map((l, k) => <polyline key={k} points={pts(l.map((v) => (Number.isFinite(v) && Math.abs(v) < 1e9 ? v : NaN)).filter((v) => !Number.isNaN(v)))} fill="none" stroke={k ? "var(--text-tertiary)" : "var(--series-1)"} strokeWidth={k ? 1 : 1.5} strokeDasharray={k ? "3 2" : undefined} />)}
    </svg>
  );
}

export function ApcPanel() {
  const [url, setUrl] = useState(() => { try { return localStorage.getItem("fabelica:apc-url") ?? ""; } catch { return ""; } });
  const [on, setOn] = useState(false), [error, setError] = useState("");
  const [vals, setVals] = useState<Record<string, number>>({});
  const hist = useRef<Record<string, number[]>>({});
  useEffect(() => {
    if (!on) return;
    let live = true, timer = 0;
    const tick = async () => {
      try {
        const r = await invoke<[string, number][]>("apc_read", { url });
        if (!live) return;
        for (const [n, v] of r) (hist.current[n] ??= []).push(v), hist.current[n].length > KEEP && hist.current[n].shift();
        setVals(Object.fromEntries(r));
        setError("");
      } catch (e) {
        if (live) setError(String(e));
      }
      if (live) timer = window.setTimeout(tick, 1000);
    };
    void tick();
    return () => { live = false; clearTimeout(timer); };
  }, [on, url]);
  // (the APC process started here: whether it runs, its lines; connected to once it says its server)
  const [proc, setProc] = useState<[boolean, string[]]>([false, []]);
  useEffect(() => {
    let live = true, timer = 0;
    const tick = async () => {
      const p = await invoke<[number, boolean, string[]]>("apc_log").catch(() => null);
      if (!live) return;
      if (p) {
        setProc([p[1], p[2]]);
        if (p[1]) watchApc();
        const at = p[1] && p[0] !== joined ? p[2].map((l) => /^apc: its server at (\S+)/.exec(l)?.[1]).find(Boolean) : undefined;
        if (at) {
          joined = p[0];
          try { localStorage.setItem("fabelica:apc-url", at); } catch { /* (a convenience) */ }
          hist.current = {};
          setVals({});
          setUrl(at);
          setOn(true);
        }
      }
      timer = window.setTimeout(tick, 1000);
    };
    void tick();
    return () => { live = false; clearTimeout(timer); };
  }, []);
  const start = async () => {
    const f = await open({ filters: [{ name: "APC file", extensions: ["apc"] }] });
    if (typeof f !== "string") return;
    setOn(false);
    setError("");
    await invoke("apc_start", { path: f }).then(watchApc, (e) => setError(String(e)));
  };
  const write = (name: string, value: number) => void invoke("apc_write", { url, name, value }).catch((e) => setError(String(e)));
  const connect = () => {
    try { localStorage.setItem("fabelica:apc-url", url); } catch { /* (a convenience) */ }
    hist.current = {};
    setVals({});
    setOn(!on);
  };
  const names = Object.keys(vals);
  const cvs = names.filter((n) => n.endsWith(".SP")).map((n) => n.slice(0, -3));
  const mvs = names.filter((n) => n.endsWith(".Next")).map((n) => n.slice(0, -5));
  const state = ["off", "standby", "on"][vals.State] ?? "–";
  const h = (n: string) => hist.current[n] ?? [];
  const TH = "px-1.5 text-left font-normal text-text-tertiary";
  return (
    <div className="font-sans">
      <div className="mb-2 flex flex-wrap items-center gap-2">
        <span className="text-2xs text-text-secondary">APC server</span>
        <input value={url} onChange={(e) => setUrl(e.target.value)} disabled={on} placeholder="opc.tcp://<its PC's address>:4850/" className="h-6 w-72 rounded-control border border-border-control bg-surface-panel px-1.5 font-mono text-2xs" />
        <button type="button" onClick={connect} disabled={!on && !url.trim()} className="h-6 rounded-control border border-border-control bg-surface-panel px-2 text-2xs hover:bg-surface-hover">{on ? "Disconnect" : "Connect"}</button>
        <button type="button" onClick={() => void (proc[0] ? invoke("apc_stop").then(() => on && connect()) : start())} className="h-6 rounded-control border border-border-control bg-surface-panel px-2 text-2xs hover:bg-surface-hover">{proc[0] ? "Stop the APC" : "Start an APC file…"}</button>
        {on && names.length > 0 && (
          <>
            <span className={cn("text-2xs", state === "on" ? "text-status-success" : "text-text-secondary")}>{state}</span>
            <label className="flex items-center gap-1 text-2xs"><input type="checkbox" checked={vals.On === 1} onChange={(e) => write("On", e.target.checked ? 1 : 0)} />On</label>
            <span className="text-2xs text-text-tertiary">heartbeat {fmt(vals.Heartbeat)}</span>
          </>
        )}
      </div>
      {error && <p className="mb-1 text-2xs whitespace-pre-wrap text-status-danger">{error}</p>}
      {!on && <p className="text-2xs text-text-tertiary">An APC process runs beside a PLC (<code>fabelica --apc plant.apc</code>, or <b>Start an APC file…</b> here: a process of this PC's, connected to once its server is up); its server, at the port its file gives, is its operator station's. Connect to watch it and set it.</p>}
      {cvs.length > 0 && (
        <table className="mb-2 text-2xs">
          <thead><tr>{["Controlled", "PV", "Model", "Offset", "SP", "Min", "Max", "Predicted", "PV, SP"].map((t) => <th key={t} className={TH}>{t}</th>)}</tr></thead>
          <tbody className="font-mono">
            {cvs.map((c) => (
              <tr key={c}>
                <td className="px-1.5">{c}</td><td className="px-1.5 text-right">{fmt(vals[`${c}.PV`])}</td><td className="px-1.5 text-right">{fmt(vals[`${c}.Model`])}</td><td className="px-1.5 text-right">{fmt(vals[`${c}.Offset`])}</td>
                {["SP", "Min", "Max"].map((p) => <td key={p} className="px-1"><Setting value={vals[`${c}.${p}`]} write={(v) => write(`${c}.${p}`, v)} /></td>)}
                <td className="px-1.5 text-right">{fmt(vals[`${c}.Predicted`])}</td>
                <td className="px-1.5"><Trend lines={[h(`${c}.PV`), h(`${c}.SP`)]} /></td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {mvs.length > 0 && (
        <table className="text-2xs">
          <thead><tr>{["Manipulated", "Value", "Next", "Min", "Max", "Value"].map((t, k) => <th key={k} className={TH}>{t}</th>)}</tr></thead>
          <tbody className="font-mono">
            {mvs.map((m) => (
              <tr key={m}>
                <td className="px-1.5">{m}</td><td className="px-1.5 text-right">{fmt(vals[`${m}.Value`])}</td><td className="px-1.5 text-right">{fmt(vals[`${m}.Next`])}</td>
                {["Min", "Max"].map((p) => <td key={p} className="px-1"><Setting value={vals[`${m}.${p}`]} write={(v) => write(`${m}.${p}`, v)} /></td>)}
                <td className="px-1.5"><Trend lines={[h(`${m}.Value`)]} /></td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {proc[1].length > 0 && (
        <div className="mt-2 font-mono text-2xs text-text-tertiary">
          {!proc[0] && <div>(the APC process has ended)</div>}
          {proc[1].slice(-3).map((l, k) => <div key={k} className="truncate" title={l}>{l}</div>)}
        </div>
      )}
    </div>
  );
}
