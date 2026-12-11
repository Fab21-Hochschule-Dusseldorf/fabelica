// The component library of a Modelica diagram (as nomospice's is of SPICE parts): its classes as a
// tree of packages, those placed last first; typed words rank them (Enter places the best); the
// class chosen drawn as it is placed, its connectors and parameters, and what it does: its short
// experiment's curves (modelica.rs preview_spec, run by a process of its own, kept on disk).
import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { SymbolDef } from "./types";
import { dirOf, loadSymbols, NEW_MCU, placeMo, recentMo, useS } from "./store";
import { symKey } from "./geom";
import { MULTIBODY_PACKAGE, rankClasses, type MoClass } from "./catalog";
import { ClassIcon } from "./Schematic";
import { packageTree, rank, type Pkg } from "./MoPanels";
import { useMoClasses } from "./moClasses";
import { domainStyle } from "./domains";
import { closeDialog as close, FIELD, Modal } from "./ui/dialog";
import { cn } from "@/lib/utils";

interface Row { key: string; depth: number; label: string; cls?: MoClass; path?: string; open?: boolean; count?: number }

const own = (q: string) => q.slice(q.lastIndexOf(".") + 1);
const pkgOf = (q: string) => q.slice(0, Math.max(0, q.lastIndexOf(".")));
const count = (p: Pkg): number => p.classes.length + [...p.pkgs.values()].reduce((n, k) => n + count(k), 0);

export function MoCatalog() {
  const all = useMoClasses("");
  const [q, setQ] = useState("");
  const recent = useMemo(recentMo, []);
  // (open at first: those placed last, the folder's, the Fabelica library and its packages; the MSL's closed)
  const [open, setOpen] = useState(() => new Set(["recent", "p:This folder", "p:SPICE blocks (this folder)", "p:Fabelica", `p:${MULTIBODY_PACKAGE}`]));
  const [sel, setSel] = useState("");
  const listRef = useRef<HTMLUListElement>(null);
  const tree = useMemo(() => packageTree(all), [all]);
  const searching = !!q.trim();
  const rows = useMemo(() => {
    const out: Row[] = [];
    const leaf = (c: MoClass, depth: number, key: string, path?: string) => out.push({ key, depth, label: own(c[0]), cls: c, path });
    if (searching) {
      for (const c of rankClasses(q, all, recent, 400)) leaf(c, 0, `h:${c[0]}`, pkgOf(c[0]));
      return out;
    }
    const placed = recent.flatMap((r) => all.filter((c) => c[0] === r));
    if (placed.length) {
      out.push({ key: "recent", depth: 0, label: "Recently used", count: placed.length, open: open.has("recent") });
      if (open.has("recent")) placed.forEach((c) => leaf(c, 1, `r:${c[0]}`, pkgOf(c[0])));
    }
    const walk = (p: Pkg, depth: number) => {
      const pkgs = [...p.pkgs.values()].sort((a, b) => (depth === 0 ? rank(a.name) - rank(b.name) : 0) || a.name.localeCompare(b.name));
      for (const k of pkgs) {
        const key = `p:${k.full}`, o = open.has(key);
        out.push({ key, depth, label: k.name === "Modelica" ? "Modelica Standard Library" : k.name, count: count(k), open: o });
        if (o) walk(k, depth + 1);
      }
      // (a class listed twice, in the MultiBody group and in its MSL package: each row its own key)
      for (const c of [...p.classes].sort((a, b) => a[0].localeCompare(b[0]))) leaf(c, depth, `c:${p.full}/${c[0]}`);
    };
    walk(tree, 0);
    return out;
  }, [searching, q, all, recent, open, tree]);
  // the selection: kept while it is shown, else the first class (a search's best: Enter places it)
  const at = rows.findIndex((r) => r.key === sel);
  const i = at >= 0 ? at : Math.max(0, rows.findIndex((r) => r.cls));
  const row = rows[i], cur = row?.cls;
  useEffect(() => { listRef.current?.children[i]?.scrollIntoView({ block: "nearest" }); }, [i]);
  const toggle = (r: Row, to = !r.open) => {
    if (r.cls || searching) return;
    const next = new Set(open);
    if (to) next.add(r.key);
    else next.delete(r.key);
    setOpen(next);
  };
  const pick = (c = cur) => {
    if (!c) return row && toggle(row); // (a package: Enter opens or closes it)
    close();
    void placeMo(c[0]);
  };
  const move = (to: number) => rows[to] && setSel(rows[to].key);
  return (
    <Modal title="Component Library" wide="xl" ok="Place" onSubmit={() => pick()}>
      <input
        data-autofocus className={FIELD} spellCheck={false} placeholder="Search classes… (e.g. valve, pump, first order, PID)" value={q}
        onChange={(e) => (setQ(e.target.value), setSel(""))}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") e.preventDefault(), move(Math.min(i + 1, rows.length - 1));
          if (e.key === "ArrowUp") e.preventDefault(), move(Math.max(i - 1, 0));
          // (in a package: right opens it, left closes it; in a class: left goes to its package)
          if (e.key === "ArrowRight" && row && !row.cls && !row.open) e.preventDefault(), toggle(row, true);
          if (e.key === "ArrowLeft" && row && !searching) {
            e.preventDefault();
            if (!row.cls && row.open) toggle(row, false);
            else move(rows.slice(0, i).map((r) => r.depth < row.depth && !r.cls).lastIndexOf(true));
          }
        }}
      />
      <div className="grid h-[34rem] grid-cols-[minmax(16rem,1fr)_1.6fr] gap-2">
        <ul ref={listRef} role="tree" aria-label="Classes" className="overflow-auto rounded-control border border-border py-0.5">
          {rows.map((r, j) => (
            <li key={r.key} role="treeitem" aria-expanded={r.cls ? undefined : r.open} aria-selected={j === i}>
              <button type="button" onClick={() => (setSel(r.key), r.cls || toggle(r))} onDoubleClick={() => r.cls && pick(r.cls)}
                title={r.cls ? `${r.cls[0]}${r.cls[1] ? `: ${r.cls[1]}` : ""}` : undefined} style={{ paddingLeft: 6 + r.depth * 14 }}
                className={cn("flex h-[24px] w-full items-center gap-1.5 pr-2 text-left text-xs", j === i ? "bg-menu-highlight text-text-strong" : "text-text")}>
                {!r.cls && <span className="w-3 shrink-0 text-text-tertiary">{r.open ? "▾" : "▸"}</span>}
                <span className={cn("min-w-0 truncate", !r.cls && r.depth === 0 && "font-medium", r.cls && "font-mono")}>{r.label}</span>
                {r.path && <span className="min-w-0 flex-1 truncate text-right text-2xs text-text-tertiary">{r.path}</span>}
                {r.count != null && <span className="ml-auto shrink-0 text-2xs text-text-tertiary">{r.count}</span>}
              </button>
            </li>
          ))}
          {!rows.length && <li className="p-3 text-xs text-text-tertiary">{q ? "Nothing found." : "No classes."}</li>}
        </ul>
        <div className="min-w-0 overflow-auto rounded-control border border-border bg-surface-raised p-3">
          {cur ? <ClassDetails key={cur[0]} c={cur} /> : <div className="text-xs text-text-tertiary">{row ? "Open a package: double-click or Enter places a class." : "No selection"}</div>}
        </div>
      </div>
      <div className="text-2xs text-text-tertiary">↑↓ choose · → ← open, close · ↵ or double-click place · elsewhere: drag a class from the Library panel onto the diagram, or double-click the diagram to find one where you clicked</div>
    </Modal>
  );
}

const PIN_KIND: Record<string, string> = { fluid: "fluid port", heat: "heat port", mech: "flange", elec: "pin", real: "Real", bool: "Boolean", int: "Integer" };
const pinKind = (p: SymbolDef["pins"][number]) => `${PIN_KIND[p.domain ?? ""] ?? "connector"}${p.dir === "in" ? " input" : p.dir === "out" ? " output" : ""}`;

/** A connector's mark: an input a filled triangle, an output a hollow one, a port a dot; its domain's color. */
function PinMark({ p }: { p: SymbolDef["pins"][number] }) {
  const c = domainStyle(p.domain ?? "").color;
  return (
    <svg viewBox="0 0 12 12" className="h-3 w-3 shrink-0" aria-hidden="true">
      {p.dir === "in" ? <polygon points="1,1 11,6 1,11" fill={c} /> : p.dir === "out" ? <polygon points="1.5,1.5 10.5,6 1.5,10.5" fill="none" stroke={c} strokeWidth={1.4} /> : <circle cx={6} cy={6} r={4.5} fill={c} />}
    </svg>
  );
}

/** A class as it is placed: its icon, its connectors (pointed at: marked in the icon), its
 *  parameters, what it does. */
function ClassDetails({ c }: { c: MoClass }) {
  const name = c[0], def = useS((s) => s.lib[symKey(name)]);
  const [hi, setHi] = useState<string | null>(null), [allParams, setAllParams] = useState(false);
  useEffect(() => {
    if (def || name === NEW_MCU) return;
    const t = setTimeout(() => void loadSymbols([{ t: "sym", sym: name, x: 0, y: 0, rot: "R0", attrs: {} }]).catch(() => {}), 80);
    return () => clearTimeout(t);
  }, [name, def]);
  const inst = own(name)[0]?.toLowerCase() + own(name).slice(1) + "1";
  const from = name.startsWith("Modelica.") ? "Modelica Standard Library" : name.includes(".") ? name.split(".")[0] : "this folder";
  const params = def?.params ?? [];
  // (the entry for a new MCU block: no class yet, what it makes)
  if (name === NEW_MCU) return (
    <>
      <div className="font-mono text-sm break-all text-text-strong">{name}</div>
      <p className="mt-1 text-xs leading-relaxed text-text-secondary">{c[1]}. Its pins, program and firmware are then in Properties &gt; Microcontroller.</p>
    </>
  );
  return (
    <>
      <div className="font-mono text-sm break-all text-text-strong">{name}</div>
      <div className="text-2xs text-text-tertiary">{c[2] === "signal" ? "connector" : c[2] === "spice" ? "SPICE block" : "model"} · {from} · placed as {inst}</div>
      {c[1] && <p className="mt-1 text-xs leading-relaxed text-text-secondary">{c[1]}</p>}
      <div className="mt-2 grid grid-cols-[11rem_minmax(0,1fr)] items-center gap-3">
        {def ? <ClassIcon def={def} hi={hi} className="h-36 w-44" /> : <div className="grid h-36 place-items-center text-2xs text-text-tertiary">…</div>}
        <ul aria-label="Connectors" className="space-y-1 text-xs">
          {def?.pins.map((p) => (
            <li key={p.name} onMouseEnter={() => setHi(p.name)} onMouseLeave={() => setHi(null)} className={cn("flex items-baseline gap-1.5 rounded-control px-1", hi === p.name && "bg-selection-soft")}>
              <span className="self-center"><PinMark p={p} /></span>
              <span className="shrink-0 font-mono text-text">{p.name}{p.dim ? `[${p.dim}]` : ""}</span>
              <span className="shrink-0 text-text-secondary">{pinKind(p)}</span>
              {p.desc && <span className="min-w-0 truncate text-2xs text-text-tertiary" title={p.desc}>{p.desc}</span>}
            </li>
          ))}
          {def && !def.pins.length && <li className="text-2xs text-text-tertiary">no connectors</li>}
        </ul>
      </div>
      <Behaviour name={name} />
      {params.length > 0 && (
        <div className="mt-3">
          <div className="mb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase">Parameters</div>
          <table className="w-full table-fixed text-xs">
            <tbody>
              {(allParams ? params : params.slice(0, 6)).map(([n, v, d]) => (
                <tr key={n} className="align-baseline">
                  <td className="w-[30%] truncate pr-2 font-mono text-text" title={n}>{n}</td>
                  <td className="w-[22%] truncate pr-2 font-mono text-text-secondary" title={v}>{v || "—"}</td>
                  <td className="truncate text-2xs text-text-tertiary" title={d}>{d}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {params.length > 6 && <button type="button" className="mt-1 text-2xs text-text-secondary underline-offset-2 hover:text-text-strong hover:underline" onClick={() => setAllParams(!allParams)}>{allParams ? "fewer" : `all ${params.length} parameters`}</button>}
        </div>
      )}
    </>
  );
}

interface Preview { title: string; x: string; y: string; curves: { label: string; x: number[]; y: number[] }[] }
/** Previews by class while the app runs (the backend keeps them on disk too). */
const previews = new Map<string, Preview | string>();

/** What a class does: its short experiment's curves, computed when it is rested on; none for a
 *  class shown by its icon alone. */
function Behaviour({ name }: { name: string }) {
  const path = useS((s) => s.path), libraries = useS((s) => s.libraries);
  const [got, setGot] = useState(previews.get(name));
  useEffect(() => {
    let live = true;
    setGot(previews.get(name));
    if (previews.has(name)) return;
    // (arrow keys run through the list: only the class rested on is run)
    const t = setTimeout(() => {
      void invoke<Preview>("mo_preview", { class: name, dir: dirOf(path), libraries }).then((p) => p, (e) => String(e)).then((p) => {
        if (p === "asked for another") return;
        previews.set(name, p);
        if (live) setGot(p);
      });
    }, 300);
    return () => ((live = false), clearTimeout(t));
  }, [name]); // eslint-disable-line react-hooks/exhaustive-deps
  if (got === undefined) return <div className="mt-3 grid h-48 place-items-center rounded-control border border-border bg-surface-panel text-2xs text-text-tertiary">running its experiment…</div>;
  if (typeof got === "string") return got.startsWith("no preview") ? null : <div className="mt-3 text-2xs text-text-tertiary">no preview: {got}</div>;
  return <PreviewChart p={got} />;
}

/** A number for an axis: three digits. */
const fmt = (v: number) => (v !== 0 && (Math.abs(v) < 1e-3 || Math.abs(v) >= 1e5) ? v.toExponential(1) : String(Number(v.toPrecision(3))));

/** A preview's curves on one pair of axes (0 in the y range), each in a series color, named below. */
function PreviewChart({ p }: { p: Preview }) {
  const [W, H, L, B, T, R] = [460, 200, 46, 30, 10, 12];
  const xs = p.curves.flatMap((c) => c.x).filter(Number.isFinite), ys = p.curves.flatMap((c) => c.y).filter(Number.isFinite);
  if (!xs.length || !ys.length) return null;
  let [x0, x1] = [Math.min(...xs), Math.max(...xs)], [y0, y1] = [Math.min(0, ...ys), Math.max(0, ...ys)];
  if (x1 - x0 < 1e-12) x1 = x0 + 1;
  if (y1 - y0 < 1e-12) y1 = y0 + 1;
  // (a bound a hair from 0, a pump's backflow through its check valve: 0)
  if (Math.abs(x0) < 0.01 * (x1 - x0)) x0 = Math.min(0, x1) === 0 ? 0 : x0;
  if (Math.abs(y0) < 0.01 * (y1 - y0)) y0 = 0;
  const px = (x: number) => L + ((x - x0) / (x1 - x0)) * (W - L - R), py = (y: number) => H - B - ((y - y0) / (y1 - y0)) * (H - B - T);
  return (
    <figure className="mt-3 rounded-control border border-border bg-surface-panel p-2">
      <figcaption className="flex items-baseline gap-2 text-xs">
        <span className="font-medium text-text">{p.title}</span>
        {p.y && <span className="text-2xs text-text-tertiary">{p.y} over {p.x.toLowerCase()}</span>}
      </figcaption>
      <svg viewBox={`0 0 ${W} ${H}`} className="h-48 w-full" role="img" aria-label={`${p.title}: ${p.curves.map((c) => c.label).join(", ")}`}>
        <g stroke="var(--border-control)" strokeWidth={1}>
          <line x1={L} y1={py(y0)} x2={W - R} y2={py(y0)} />
          <line x1={L} y1={T} x2={L} y2={H - B} />
          {y0 < 0 && y1 > 0 && <line x1={L} y1={py(0)} x2={W - R} y2={py(0)} strokeDasharray="3 3" />}
        </g>
        <g className="fill-[var(--text-tertiary)]" fontSize={10}>
          <text x={L - 4} y={py(y1) + 4} textAnchor="end">{fmt(y1)}</text>
          <text x={L - 4} y={py(y0) + 4} textAnchor="end">{fmt(y0)}</text>
          <text x={L} y={H - B + 13} textAnchor="middle">{fmt(x0)}</text>
          <text x={W - R} y={H - B + 13} textAnchor="end">{fmt(x1)}</text>
          <text x={(L + W - R) / 2} y={H - 4} textAnchor="middle">{p.x}</text>
        </g>
        {p.curves.map((c, k) => (
          <polyline key={k} fill="none" stroke={`var(--series-${(k % 8) + 1})`} strokeWidth={1.8} strokeLinejoin="round"
            points={c.x.map((x, j) => (Number.isFinite(x) && Number.isFinite(c.y[j]) ? `${px(x).toFixed(1)},${py(c.y[j]).toFixed(1)}` : "")).filter(Boolean).join(" ")} />
        ))}
      </svg>
      {p.curves.length > 1 || p.curves[0]?.label ? (
        <div className="flex flex-wrap gap-x-3 gap-y-0.5 px-1 text-2xs text-text-secondary">
          {p.curves.map((c, k) => (
            <span key={k} className="flex items-center gap-1"><span className="inline-block h-0.5 w-3" style={{ background: `var(--series-${(k % 8) + 1})` }} />{c.label}</span>
          ))}
        </div>
      ) : null}
    </figure>
  );
}
