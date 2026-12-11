// A time-controlled switch (tclose, topen) as a form: the times it switches at, when it is closed
// (a preview), and its Value: the times, as the netlister reads them (a PWL of its own drives it).
import { useMemo, useState } from "react";
import { si, spiceNum, switchTimesWarning, tokens } from "./spice";
import { Field, FIELD, SpiceLine } from "./ui/dialog";
import { Button } from "./ui/button";

/** The symbols of time-controlled switches: whether closed at the start. */
export const TIMED: Record<string, boolean> = { tclose: false, topen: true };

export function SwitchTimes({ value, set, closed }: { value: string; set: (v: string) => void; closed: boolean }) {
  // the rows as typed (an emptied one stays until removed); Value: the filled ones
  const [rows, setRows] = useState(() => (tokens(value).length ? tokens(value) : [""]));
  const put = (r: string[]) => (setRows(r), set(r.map((t) => t.trim()).filter(Boolean).join(" ")));
  const times = rows.map((t) => t.trim()).filter(Boolean);
  const loose = rows.find((t) => tokens(t).length > 1); // (`1 m`: two items; `{2 * T}` is one)
  const warn = loose ? `${loose}: one value, no blanks (or in {…})` : switchTimesWarning(times);
  const now = (k: number) => (k % 2 === 0) !== closed; // closed after the k-th time
  let filled = 0;
  return (
    <>
      <Field label="Switches at" hint={times.length ? "each time toggles it; 0: from the start" : `none: it stays ${closed ? "closed" : "open"}`} warn={warn}>
        <div className="flex flex-col gap-1">
          {rows.map((t, r) => {
            const k = t.trim() ? filled++ : -1;
            return (
              <div key={r} className="flex items-center gap-1">
                <input className={FIELD} value={t} placeholder="time" spellCheck={false} data-autofocus={r === 0 || undefined} aria-label={`time ${r + 1}`}
                  onChange={(e) => put(rows.map((x, i) => (i === r ? e.target.value : x)))} />
                <span className="w-3 text-2xs text-text-tertiary">s</span>
                <span className="w-12 shrink-0 text-2xs text-text-tertiary">{k < 0 ? "" : now(k) ? "closes" : "opens"}</span>
                <button type="button" aria-label="Remove time" className="px-1 text-text-tertiary hover:text-status-danger" onClick={() => put(rows.filter((_, i) => i !== r))}>×</button>
              </div>
            );
          })}
          <Button type="button" size="sm" className="self-start" onClick={() => setRows([...rows, ""])}>Add time</Button>
        </div>
      </Field>
      <Field label="Closed">
        <div className="flex flex-col gap-2">
          <Preview times={warn ? [] : times} closed={closed} />
          <SpiceLine>{times.join(" ") || "(no times)"}</SpiceLine>
        </div>
      </Field>
    </>
  );
}

/** When the switch is closed: high, open: low, over the times and a quarter beyond the last; each
 *  switching time at its edge, the end of the time axis bottom right (as the source preview). */
function Preview({ times, closed }: { times: string[]; closed: boolean }) {
  const ts = useMemo(() => times.map((t) => spiceNum(t)), [times]);
  const W = 260, H = 84, L = 44, P = 6, PY = 16; // L: room for the state labels on the left
  if (ts.some((t) => t === null)) return <div className="flex h-[84px] items-center justify-center rounded-control border border-border text-center text-2xs text-text-tertiary">Preview needs plain numbers<br />(parameters are evaluated in the simulation)</div>;
  const end = Math.max(...(ts as number[]), 0) * 1.25 || 1e-3;
  const sx = (t: number) => L + ((W - L - P) * t) / end, sy = (on: boolean) => (on ? PY : H - PY);
  let on = closed;
  const pts: [number, boolean][] = [[0, on]];
  for (const t of ts as number[]) (pts.push([t, on]), (on = !on), pts.push([t, on]));
  pts.push([end, on]);
  // (an edge's time beside it, halfway up; not those at 0, nor more than fit)
  const edges = (ts as number[]).filter((t) => t > 0).slice(0, 6);
  return (
    <div className="relative rounded-control border border-border bg-surface-schematic-canvas">
      <svg width={W} height={H} className="block">
        {edges.map((t) => <line key={t} x1={sx(t)} x2={sx(t)} y1={PY} y2={H - PY} stroke="var(--border)" strokeDasharray="2 3" />)}
        <polyline fill="none" stroke="var(--series-1)" strokeWidth={1.6} points={pts.map(([t, v]) => `${sx(t)},${sy(v)}`).join(" ")} />
      </svg>
      <span className="absolute left-1 font-mono text-2xs text-text-tertiary" style={{ top: PY - 8 }}>closed</span>
      <span className="absolute left-1 font-mono text-2xs text-text-tertiary" style={{ top: H - PY - 8 }}>open</span>
      {edges.map((t) => <span key={t} className="absolute font-mono text-2xs text-text-secondary" style={{ left: sx(t) + 3, top: H / 2 - 8 }}>{si(t, "s", 3)}</span>)}
      <span className="absolute bottom-0 right-1 font-mono text-2xs text-text-tertiary">{si(end, "s", 3)}</span>
    </div>
  );
}
