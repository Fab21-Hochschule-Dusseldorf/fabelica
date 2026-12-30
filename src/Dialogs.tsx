import { memo, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { message, open } from "@tauri-apps/plugin-dialog";
import type { Item, LibEntry, LibSource, SymbolDef } from "./types";
import { addTrace, analysisItem, commit, placeMo, createSubsystem, currentTab, dirOf, exportCode, exportMtp, fileName, forDoc, isModelicaDoc, isSymbolDoc, loadSymbols, placePart, placeSymbol, setCoupling, type Coupling, setPlot, setYAxis, useS } from "./store";
import { defOf, editMo, funcsIn, NET_DIRECTIVE, pinLine, portOf, POWER_ANY, powersIn, prefixOf, signalKind, signalOf, splitMods, symBox, symKey, twoPortIn, vexpr } from "./geom";
import { MODEL_GROUPS, modelGroup, PART_GROUPS, partGroup, pinSide, remember, sourceGroups, type SourceGroup } from "./catalog";
import { shapeEl, SymTexts } from "./Schematic";
import { Button } from "./ui/button";
import { closeDialog as close, Field, FIELD, Modal, numHelp, NumField, Rows, Select, TextField } from "./ui/dialog";
import { SourceEditor } from "./SourceEditor";
import { SwitchTimes, TIMED } from "./SwitchEditor";
import { SimDialog } from "./SimDialog";
import { DirectiveDialog } from "./DirectiveDialog";
import { analysisEditable, analysisEditableAt, analysisLine, analysisLineIndex, analysisOptions, balanced, exprUnit, FFT_DEFAULT, FFT_WINDOWS, getParam, paramValue, setParam, spiceNum, tokens, xUnitOf, type FftWindow, si } from "./spice";
import { cn, keys as shortcut } from "@/lib/utils";
import thirdParty from "./third-party.json";
import { checkForUpdate } from "./updater";
import { useMoClasses } from "./moClasses";
import { Palette } from "./CommandPalette";
import { SettingsDialog, type SettingsPage } from "./SettingsDialog";
import { ExportDialog } from "./ExportDialog";
import { MoCatalog } from "./MoCatalog";
import { prefs } from "./prefs";


/** The attributes the part form shows as fields (the rest: "Other attributes"), and the other
 *  LTspice attributes in their spelling (rows typed in another case are saved so). */
const SHOWN = ["InstName", "Value", "Value2", "SpiceLine"];
const MORE = ["Prefix", "SpiceLine2", "SpiceModel", "Description"];

/** A semiconductor's common instance parameters, kept where LTspice keeps them, in Value2
 *  (`l=0.18u w=1u`): [key, label, unit, hint, placeholder]. The rest stays as typed in Value2.
 *  A switch's Ron and Roff too: SPICE reads them only in a .model, the netlister writes one of the
 *  part's own (its model's, with these). */
type Param = [string, string, string, string, string?];
const AREA_M: Param[] = [["area", "Area factor", "", "relative to the model's"], ["m", "Multiplier", "", "devices in parallel"]];
const SWITCH: Param[] = [["Ron", "On resistance", "Ω", "closed; the built-in models' is 1µ (0 cannot be simulated)", "the model's"], ["Roff", "Off resistance", "Ω", "open; the built-in models' is 1Meg", "the model's"]];
const INSTANCE: Record<string, Param[]> = {
  M: [["l", "Length L", "m", "channel length, e.g. 180n (not for power MOSFETs: VDMOS)"], ["w", "Width W", "m", "channel width, e.g. 1u"], ["m", "Multiplier", "", "devices in parallel"]],
  Q: AREA_M,
  D: AREA_M,
  S: [...SWITCH, ["Vt", "Threshold voltage", "V", "closed while V(NC+,NC-) > Vt; the built-in model's is 0.5", "the model's"], ["Vh", "Hysteresis voltage", "V", "closes above Vt+Vh, opens below Vt−Vh", "the model's"]],
  W: [...SWITCH, ["It", "Threshold current", "A", "closed while the controlling source's current > It; the built-in model's is 1m", "the model's"], ["Ih", "Hysteresis current", "A", "closes above It+Ih, opens below It−Ih", "the model's"]],
};
/** The fields of a time-controlled switch: its threshold is its own control's. */
const TIMED_PARAMS = ["Ron", "Roff"];
/** A time-controlled switch's Ron and Roff without one of its own (its model is nomospice's). */
const TIMED_DEFAULT: Record<string, string> = { Ron: "1µ", Roff: "1Meg" };

/** Edits a part or a net label; `onDone` receives the result (commit in place, or start placing it).
 *  Comments and directives use DirectiveDialog. */
function ItemForm({ item, title, onDone }: { item: Item; title: string; onDone: (it: Item) => void }) {
  const lib = useS((s) => s.lib);
  // (a label in a symbol is one of its pins: a PIN line always, where its name shows)
  const symbol = useS((s) => isSymbolDoc(s.path));
  const [it, setIt] = useState(item.t === "flag" && symbol ? forDoc(item) ?? item : item);
  const attr = (k: string) => (it.t === "sym" ? it.attrs[k] ?? "" : "");
  const setAttr = (k: string, v: string) => it.t === "sym" && setIt({ ...it, attrs: { ...it.attrs, [k]: v } });
  const def = it.t === "sym" ? defOf(lib, it) : undefined;
  // the other attributes (LTspice's attribute editor: Prefix X to call a subcircuit, SpiceModel …)
  const [extra, setExtra] = useState<string[][]>(() => (item.t === "sym" ? Object.entries(item.attrs).filter(([k]) => !SHOWN.includes(k)) : []));
  const done = () => {
    // (a shown field's value not written yet: said under it; one of a field no longer shown, another prefix: dropped)
    if (Object.entries(drafts).some(([k, d]) => d != null && INSTANCE[prefix]?.some(([f]) => f === k))) return;
    // empty attributes go, except an emptied SpiceLine over a symbol default (missing = the default);
    // sorted as the .asc reader gives them, so an unchanged part compares equal
    if (it.t === "sym") {
      const own = Object.entries(it.attrs).filter(([k, v]) => SHOWN.includes(k) && (v.trim() || (k === "SpiceLine" && def?.spice_line)));
      // a row naming one of the fields above (Value …) sets it: rows come last and win; LTspice's
      // attribute names in their own spelling (`prefix` is Prefix), as the netlister reads them
      // (only the other names: a row spelled `value` from a file is not the Value field, which the
      // user may have edited above; a row named exactly Value is, and wins)
      const canon = (k: string) => MORE.find((n) => n.toLowerCase() === k.toLowerCase()) ?? k;
      const more = extra.map(([k, v]) => [canon(k.trim()), v] as [string, string]).filter(([k, v]) => k && v.trim());
      onDone({ ...it, attrs: Object.fromEntries([...new Map([...own, ...more])].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) });
    }
    else if (it.t === "flag" && !it.name.trim() && !symbol) close(); // (a symbol's pin may have no name)
    else onDone(it);
  };
  // independent sources (V, I; not the controlled E/G/F/H) get the waveform form
  // the part's own Prefix wins, as in the netlist — as typed in the rows below, live
  const row = (name: string) => extra.filter(([k]) => k.trim().toLowerCase() === name).at(-1)?.[1] ?? ""; // the last row wins, as saved
  const prefixRow = row("prefix");
  const [drafts, setDrafts] = useState<Record<string, string | undefined>>({});
  const prefix = it.t === "sym" ? prefixOf({ ...it, attrs: { ...it.attrs, Prefix: prefixRow } }, def) : "";
  const source = prefix === "V" || prefix === "I";
  // a time-controlled switch (tclose, topen): its Value the times it switches at
  const timed = prefix === "S" && def ? TIMED[symKey(def.name)] : undefined;
  // R, C, L: show how SPICE reads a single value (1M is a milliohm, 10F ten femtofarad)
  const unit = ({ R: "Ω", C: "F", L: "H" } as Record<string, string>)[prefix];
  // a plain value only: not `10µ Rser=0.1`, not LTspice's behavioural `R=V(a)*1k`
  const valueHelp = unit && !/[\s=(]/.test(attr("Value").trim()) ? numHelp(attr("Value"), unit, (v) => setAttr("Value", v)) : null;
  return (
    <Modal title={title} onSubmit={done} wide={source ? "xl" : timed !== undefined}>
      {it.t === "sym" && (
        <>
          <div className="text-2xs text-text-tertiary">{def?.desc ?? it.sym} · {it.sym}</div>
          <TextField label="Instance name" value={attr("InstName")} set={(v) => setAttr("InstName", v)} />
          {source ? <SourceEditor attrs={it.attrs} setAttrs={(attrs) => setIt({ ...it, attrs })} current={prefix === "I"} spiceLine={def?.spice_line} /> : (
            <>
              {timed !== undefined ? <SwitchTimes value={attr("Value")} set={(v) => setAttr("Value", v)} closed={timed} /> : (
                <TextField label="Value" value={attr("Value")} set={(v) => setAttr("Value", v)} autofocus unit={unit}
                  {...(valueHelp ?? {})} hint={unit ? "e.g. 4.7k, 100n, 1Meg; LTspice extras like Rser=0.1 may follow" : prefix === "S" || prefix === "W" ? `the model${prefix === "W" ? ", after the controlling source (V1 CSW)" : ""}: SW, CSW (built in) or a .model of yours` : def?.sheet ? "parameters for its schematic, e.g. R=10k (a .param R there is the default)" : undefined} />
              )}
              {/* (D, Q, M: their common instance parameters as fields; Value2 holds them, as SPICE reads them) */}
              {/* (Value2 itself with an open brace or quote: its items cannot be told apart, edited there) */}
              {INSTANCE[prefix] && !balanced(attr("Value2")) && <div className="text-2xs text-status-warning">⚠ Value2 has an unclosed brace or quote: edit it there.</div>}
              {balanced(attr("Value2")) && INSTANCE[prefix]?.filter(([k]) => timed === undefined || TIMED_PARAMS.includes(k)).map(([k, label, u, hint, placeholder]) => {
                // (a value being typed, `{2*` or `'a`: shown as typed, written once it is one closed
                // item, so the open brace does not swallow the rest of Value2; till then said)
                const v = drafts[k] ?? getParam(attr("Value2"), k);
                const set = (x: string) => {
                  const ok = !paramValue(x);
                  setDrafts({ ...drafts, [k]: ok ? undefined : x });
                  if (ok) setAttr("Value2", setParam(attr("Value2"), k, x));
                };
                const pending = drafts[k] != null ? `${paramValue(drafts[k]!)}: not in Value2` : undefined;
                // (the netlist line is Value Value2 SpiceLine SpiceLine2, and SPICE takes the last of a
                // key: one in SpiceLine (or the symbol's) or SpiceLine2 wins over this field, said)
                const has = (n: string, line: string) => ((x) => (x ? `${n} has ${k}=${x}` : ""))(getParam(line, k));
                // (the symbol's Value if the part's is empty, as the netlist does)
                const before = has("Value", it.attrs.Value?.trim() ? it.attrs.Value : def?.value ?? "");
                const after = has("SpiceLine2", row("spiceline2")) || has("SpiceLine", it.attrs.SpiceLine ?? def?.spice_line ?? ""); // (the last wins)
                let note = hint;
                if (after) note = `${after}, which comes later on the line and wins`;
                else if (before) note = getParam(attr("Value2"), k) ? `${before}; this one wins` : `${before}, in effect`;
                // (not yet written: said first, over a number's own warning)
                const help = numHelp(v, u, set);
                const shown = timed !== undefined ? TIMED_DEFAULT[k] : placeholder ?? (k === "m" || k === "area" ? "1" : "100µ (ngspice's default)");
                return <TextField key={k} label={label} value={v} set={set} unit={u} placeholder={shown} info={help.info} warn={pending ?? (help.warn || undefined)} hint={note} />;
              })}
              <TextField label="Value2" value={attr("Value2")} set={(v) => (setDrafts({}), setAttr("Value2", v))} hint={timed !== undefined ? "Ron=…, Roff=…" : prefix === "S" || prefix === "W" ? "Ron=…, Roff=…, Vt=… (W: It=…): a model of the part's own, its model's with these" : INSTANCE[prefix] ? "the instance parameters as SPICE reads them (others too: off, temp=…)" : undefined} />
              {/* the symbol's default shows as the value: emptying it visibly removes it (an empty attribute) */}
              <TextField label="SpiceLine" value={it.attrs.SpiceLine ?? def?.spice_line ?? ""} set={(v) => setAttr("SpiceLine", v)} hint={def?.spice_line ? `symbol default: ${def.spice_line}` : undefined} />
            </>
          )}
          <Field label="Other attributes" hint={`e.g. Prefix X to call a subcircuit model instead of the ${def?.prefix || "symbol's"} device`}>
            <Rows rows={extra} set={setExtra} a="attribute" b="value" list="sym-attrs" add="Add attribute" autofocus={false} />
          </Field>
          <datalist id="sym-attrs">{MORE.slice(0, 2).map((n) => <option key={n} value={n} />)}</datalist>
        </>
      )}
      {it.t === "flag" && symbol && (
        <>
          <Field label="Pin name" hint="the name a schematic's netlist and its block's labels go by">
            <input data-autofocus className={FIELD} value={it.name} onChange={(e) => setIt({ ...it, name: e.target.value.replace(/\s/g, "_") })} />
          </Field>
          {/* (its PIN line: where the name shows on the placed part, and how far from the pin) */}
          <Field label="Name shown" hint="on the placed part, from the pin">
            <select className={FIELD} value={pinJust(it.extra)} onChange={(e) => setIt({ ...it, extra: [`PIN ${it.x} ${it.y} ${e.target.value} ${pinOff(it.extra, e.target.value)}`, ...(it.extra ?? []).filter((l) => !l.startsWith("PIN "))] })}>
              <option value="NONE">not</option>
              <option value="LEFT">right of it (LEFT)</option>
              <option value="RIGHT">left of it (RIGHT)</option>
              <option value="TOP">below it (TOP)</option>
              <option value="BOTTOM">above it (BOTTOM)</option>
              <option value="VTOP">right of it, upright (VTOP)</option>
              <option value="VBOTTOM">left of it, upright (VBOTTOM)</option>
              <option value="VLEFT">above it, upright (VLEFT)</option>
              <option value="VRIGHT">below it, upright (VRIGHT)</option>
            </select>
          </Field>
        </>
      )}
      {it.t === "flag" && !symbol && (
        <>
          <Field label="Net name" hint="0 = ground">
            <input data-autofocus className={FIELD} value={it.name} onChange={(e) => setIt({ ...it, name: e.target.value.replace(/\s/g, "_") })} />
          </Field>
          {/* (LTspice's IOPIN: a pin of the schematic's block symbol) */}
          <Field label="Port" hint="a pin of this schematic's block symbol (Create block symbol: inputs left, outputs right)">
            <select className={FIELD} value={portOf(it.extra)} onChange={(e) => setIt({ ...it, extra: [...(it.extra ?? []).filter((l) => !l.startsWith("IOPIN ")), ...(e.target.value ? [`IOPIN ${it.x} ${it.y} ${e.target.value}`] : [])] })}>
              <option value="">none</option>
              <option value="In">input</option>
              <option value="Out">output</option>
              <option value="BiDir">bidirectional</option>
            </select>
          </Field>
        </>
      )}
    </Modal>
  );
}

/** Where a pin's name shows (its PIN line's justification: NONE … ; `none` if it has no PIN line). */
const pinJust = (extra?: string[]) => pinLine(extra)?.just ?? "NONE";
/** How far from the pin its name shows once `just`: as it was (a hidden one's 0, LTspice's, made 8). */
const pinOff = (extra: string[] | undefined, just: string) => ((p) => (p && (p.off || just === "NONE") ? p.off : 8))(pinLine(extra));

/** A symbol's attributes (SYMATTR lines: Prefix, Value, Description, SpiceModel …) and its type:
 *  a part (CELL) or a hierarchical block (BLOCK, its schematic of the same name). */
function SymbolAttrs() {
  const items = useS((s) => s.items);
  const raw = (it: Item) => (it.t === "raw" ? it.line : "");
  const [kind, setKind] = useState(() => items.map(raw).find((l) => l.startsWith("SymbolType "))?.slice(11).trim().toUpperCase() || "CELL");
  // (the value as written after the name and its one space; one without a value kept as such)
  const [rows, setRows] = useState<string[][]>(() => items.map(raw).flatMap((l) => {
    const m = /^SYMATTR (\S+) ?(.*)$/.exec(l);
    return m ? [[m[1], m[2]]] : [];
  }));
  const done = () => {
    const keep = items.filter((it) => !(it.t === "raw" && (it.line.startsWith("SYMATTR ") || it.line.startsWith("SymbolType "))));
    const attrs = rows.filter(([k]) => k.trim()).map(([k, v]): Item => ({ t: "raw", line: `SYMATTR ${k.trim().replace(/\s+/g, "")}${v ? ` ${v}` : ""}` }));
    commit([{ t: "raw", line: `SymbolType ${kind}` }, ...keep, ...attrs], []); // (the items moved: nothing selected)
    close();
  };
  return (
    <Modal title="Symbol attributes" onSubmit={done}>
      <Field label="Type" hint="a block stands for the schematic of its name beside it">
        <select className={FIELD} value={kind} onChange={(e) => setKind(e.target.value)}>
          <option value="CELL">part (CELL)</option>
          <option value="BLOCK">hierarchical block (BLOCK)</option>
        </select>
      </Field>
      <Field label="Attributes" hint="Prefix (R, C, X …), Value, Description, SpiceModel, ModelFile …: a placed part takes them">
        <Rows rows={rows} set={setRows} a="attribute" b="value" list="sym-attr-names" add="Add attribute" />
      </Field>
      <datalist id="sym-attr-names">{["Prefix", "Value", "Description", "SpiceModel", "ModelFile", "SpiceLine", "Value2"].map((n) => <option key={n} value={n} />)}</datalist>
    </Modal>
  );
}

/** The parts placed last (the tree's first group), kept per user. */
const readRecent = (): LibEntry[] => prefs.recentParts.get();

/** A row of the library's tree: a group (open or not, how many in it) or a part. */
interface TreeRow { key: string; depth: number; label: string; count?: number; open?: boolean; entry?: LibEntry; loading?: boolean }

const symbolEntry = (d: SymbolDef): LibEntry => ({ name: d.name, kind: "SYMBOL", pins: d.pins.map((p) => p.name), source: d.desc || (d.sheet ? `block: ${fileName(d.sheet)}` : ""), file: "", symbol: d.name });

/** Component library: a tree of nomospice's symbols (by what they are), the schematic folder's and
 *  blocks, the model libraries' models and subcircuits (by kind, then library), and the parts used
 *  last; a search filters it. The selected part is drawn as it will be placed, with its pins. */
function PartsDialog({ replace, kind0, libraries }: { replace?: number; kind0?: string; libraries?: boolean }) {
  const lib = useS((s) => s.lib);
  const [q, setQ] = useState("");
  const [view, setView] = useState<"parts" | "sources">(libraries ? "sources" : "parts");
  const [start, setStart] = useState<"add" | "microcap">(); // the empty-library hint's buttons act at once
  // no library in use: say where they come from (the settings are otherwise one click away)
  const [srcs, setSrcs] = useState<LibSource[] | null>(null);
  useEffect(() => void invoke<LibSource[]>("library_sources").then(setSrcs, () => {}), [view]);
  // (choosing a part's model: only models of its kind, `NPN|PNP`)
  const kinds = kind0?.toUpperCase().split("|");
  const fits = (kind: string) => !kinds || kinds.includes(kind.toUpperCase());
  const [groups, setGroups] = useState<SourceGroup[]>([]);
  useEffect(() => void invoke<[string, string, number][]>("library_groups").then((g) => setGroups(sourceGroups(g.filter(([k]) => fits(k)))), () => {}), [view]);
  const [lists, setLists] = useState<Record<string, LibEntry[] | "loading">>({});
  useEffect(() => setLists({}), [view]); // (back from the library list: read again)
  useEffect(() => () => curveCache.clear(), [view]); // (libraries changed, the dialog closed: a model's base, `ako:`, may differ)
  const [found, setFound] = useState<LibEntry[]>([]);
  const [recent, setRecent] = useState(() => readRecent().filter((e) => e.kind === "SYMBOL")); // (models: once confirmed)
  // (a model used last as the libraries in use have it now: its kind, its symbol; none, not offered)
  useEffect(() => {
    let live = true;
    const now = (e: LibEntry) => invoke<LibEntry[]>("library_search", { query: e.name, kind: null, limit: 20 }).then((hs) => hs.find((h) => h.name.toLowerCase() === e.name.toLowerCase()) ?? null, () => null);
    void Promise.all(readRecent().map((e) => (e.kind === "SYMBOL" ? e : now(e))))
      .then((es) => live && setRecent(es.filter((e, k): e is LibEntry => !!e && es.findIndex((f) => f?.name === e.name && f.kind === e.kind) === k))); // (two stored as one now: once)
    return () => void (live = false);
  }, [view]);
  // open groups: nomospice's own and the recent ones; a library's models when choosing one
  const [open, setOpen] = useState(() => new Set(["recent", ...PART_GROUPS.map((g) => `p:${g}`), ...(kind0 ? MODEL_GROUPS.map(([g]) => `m:${g}`) : [])]));
  const [sel, setSel] = useState("");
  const [hi, setHi] = useState<number | null>(null); // a pin pointed at in the preview's list
  const [text, setText] = useState("");
  const listRef = useRef<HTMLUListElement>(null);
  const ql = q.trim().toLowerCase();
  useEffect(() => {
    let live = true;
    if (!ql) return void setFound([]);
    const t = setTimeout(async () => {
      const hits = await invoke<LibEntry[]>("library_search", { query: ql, kind: kind0 ?? null, limit: 300 }).catch(() => []);
      if (live) setFound(hits);
    }, 80);
    return () => ((live = false), clearTimeout(t));
  }, [ql, kind0, view]);
  const load = (key: string, g: SourceGroup) => {
    if (lists[key]) return;
    setLists((l) => ({ ...l, [key]: "loading" }));
    // (a library of thousands: the first 500 by name; a search finds the rest)
    void invoke<LibEntry[]>("library_list", { kind: g.kinds, source: g.source, limit: 500 }).then((es) => setLists((l) => ({ ...l, [key]: es })), () => setLists((l) => ({ ...l, [key]: [] })));
  };
  const rows = useMemo(() => {
    const out: TreeRow[] = [];
    const searching = !!ql;
    const group = (key: string, label: string, count: number, depth: number, children: () => void) => {
      const o = searching || open.has(key);
      out.push({ key, label, count, depth, open: o });
      if (o) children();
    };
    const leaves = (parent: string, es: LibEntry[], depth: number) => es.forEach((entry) => out.push({ key: `${parent}/${entry.kind}:${entry.name}`, label: entry.name, depth, entry }));
    const shown = recent.filter((e) => (e.kind === "SYMBOL" ? !kinds && !!lib[symKey(e.name)] : fits(e.kind)) && (!searching || e.name.toLowerCase().includes(ql)));
    if (shown.length && !searching) group("recent", "Recently used", shown.length, 0, () => leaves("recent", shown, 1));
    if (!kinds) {
      const symbols = Object.values(lib).filter((d) => !d.name.startsWith("subckt:") && (!searching || `${d.name} ${d.desc} ${d.sheet ? fileName(d.sheet) : ""}`.toLowerCase().includes(ql)));
      for (const g of PART_GROUPS) {
        const ds = symbols.filter((d) => partGroup(d) === g).sort((a, b) => a.name.localeCompare(b.name));
        if (ds.length) group(`p:${g}`, g, ds.length, 0, () => leaves(`p:${g}`, ds.map(symbolEntry), 1));
      }
    }
    // the libraries' models: a search's hits, else the libraries by kind and source (read when opened)
    const labels = [...MODEL_GROUPS.map(([g]) => g), "Other models"];
    if (searching) {
      const hits = found.filter((e) => fits(e.kind));
      for (const label of labels) {
        const of = hits.filter((e) => modelGroup(e.kind) === label);
        if (!of.length) continue;
        group(`m:${label}`, label, of.length, 0, () => {
          for (const source of [...new Set(of.map((e) => e.source))]) {
            const es = of.filter((e) => e.source === source);
            group(`m:${label}/${source}`, source, es.length, 1, () => leaves(`m:${label}/${source}`, es, 2));
          }
        });
      }
    } else {
      for (const label of labels) {
        const of = groups.filter((g) => g.group === label);
        if (!of.length) continue;
        group(`m:${label}`, label, of.reduce((n, g) => n + g.count, 0), 0, () => {
          for (const g of of) {
            const key = `m:${label}/${g.source}`, l = lists[key];
            group(key, g.source, g.count, 1, () => (l === "loading" || !l ? out.push({ key: `${key}/…`, label: "…", depth: 2, loading: true }) : leaves(key, l.filter((e) => fits(e.kind)), 2)));
          }
        });
      }
    }
    return out;
  }, [ql, open, recent, lib, found, groups, lists, kind0]); // eslint-disable-line react-hooks/exhaustive-deps
  // (an open source group is read: also one opened by a search's end or before it loaded)
  useEffect(() => {
    if (ql) return;
    for (const g of groups) {
      const key = `m:${g.group}/${g.source}`;
      if (open.has(key) && open.has(`m:${g.group}`) && !lists[key]) load(key, g);
    }
  }, [open, groups, ql]); // eslint-disable-line react-hooks/exhaustive-deps
  // the selection: kept while it is shown, else the first part
  const at = rows.findIndex((r) => r.key === sel);
  const i = at >= 0 ? at : Math.max(0, rows.findIndex((r) => r.entry));
  const row = rows[i], cur = row?.entry;
  useEffect(() => { listRef.current?.children[i]?.scrollIntoView({ block: "nearest" }); }, [i]);
  useEffect(() => {
    let live = true;
    setHi(null);
    setText(""); // (not the last part's: the curves are known by it)
    if (cur && cur.kind !== "SYMBOL") invoke<string | null>("library_text", { name: cur.name }).then((t) => live && setText(t ?? ""), () => live && setText(""));
    return () => void (live = false);
  }, [cur?.name, cur?.kind, view]); // eslint-disable-line react-hooks/exhaustive-deps
  const toggle = (r: TreeRow, to = !r.open) => {
    if (r.entry || r.loading || ql) return;
    const next = new Set(open);
    if (to) next.add(r.key);
    else next.delete(r.key);
    setOpen(next);
  };
  const pick = async (e = cur) => {
    if (!e) return row && toggle(row); // (a group: Enter opens or closes it)
    if (!e.symbol) return; // a model type without a symbol (switch, core ...): stay open
    if (isSymbolDoc(useS.getState().path) && replace == null) return void message("A symbol holds no parts: open a schematic to place one.", { title: "fabelica" });
    prefs.recentParts.set(remember(readRecent(), e)); // (those not shown now kept: a library switched on again)
    close();
    const { items } = useS.getState();
    const target = replace != null ? items[replace] : undefined;
    if (target?.t === "sym" && e.kind !== "SYMBOL") {
      // "choose model": the part keeps its place; a subcircuit brings its own box symbol — unless the
      // part calls subcircuits through its own Prefix (X on a MOSFET symbol): its symbol stays
      const sym = e.kind === "SUBCKT" && !target.attrs.Prefix?.trim() ? e.symbol : target.sym;
      await loadSymbols([{ ...target, sym }]);
      commit(items.map((it) => (it === target ? { ...target, sym, attrs: { ...target.attrs, Value: e.name } } : it)));
    } else if (e.kind === "SYMBOL") placeSymbol(e.name);
    else placePart(e.symbol, e.name);
  };
  // distinct keys: switching views mounts a fresh dialog, so focus lands in the new view
  if (view === "sources") return <Modal key="sources" title="Model Libraries" wide="xl" ok="Done" onSubmit={() => (libraries ? close() : (setStart(undefined), setView("parts")))}><Sources start={start} /></Modal>;
  const setUp = (s: "add" | "microcap") => (setStart(s), setView("sources"));
  const move = (to: number) => rows[to] && setSel(rows[to].key);
  return (
    <Modal key="parts" title={replace != null ? "Choose Model" : "Component Library"} wide="xl" ok={replace != null ? "Use model" : "Place"} onSubmit={() => pick()}>
      <div className="flex gap-2">
        <input
          data-autofocus className={FIELD} placeholder="Search symbols, models, subcircuits… (e.g. 2N2222, 1N4148, TL072)" value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") e.preventDefault(), move(Math.min(i + 1, rows.length - 1));
            if (e.key === "ArrowUp") e.preventDefault(), move(Math.max(i - 1, 0));
            // (in a group: right opens it, left closes it; in a part: left goes to its group)
            if (e.key === "ArrowRight" && row && !row.entry && !row.open) e.preventDefault(), toggle(row, true);
            if (e.key === "ArrowLeft" && row && !q) {
              e.preventDefault();
              if (!row.entry && row.open) toggle(row, false);
              else move(rows.slice(0, i).map((r) => r.depth < row.depth && !r.entry).lastIndexOf(true));
            }
          }}
        />
        <Button type="button" onClick={() => setView("sources")}>Libraries…</Button>
      </div>
      {srcs && !srcs.some((s) => s.enabled) && (
        <div className="flex flex-wrap items-center gap-2 rounded-control border border-border bg-surface-panel p-2 text-xs text-text-secondary">
          <span className="min-w-0 flex-1">
            No model library in use: besides the symbols, only fabelica's default models (1N4148, 2N3904, 2N3906, switches) are here.
            {srcs.length > 0 && ` Listed but switched off: ${[...new Set(srcs.map((s) => s.name))].join(", ")}. Switch them on under Libraries… (their own license terms apply).`}
          </span>
          {!srcs.some((s) => /micro-cap/i.test(s.name)) && <Button type="button" size="sm" onClick={() => setUp("microcap")}>Micro-Cap 12 from mc12cd.zip…</Button>}
          <Button type="button" size="sm" onClick={() => setUp("add")}>Add folder…</Button>
        </div>
      )}
      <div className="grid h-[26rem] grid-cols-[minmax(15rem,1fr)_1.3fr] gap-2">
        <ul ref={listRef} role="tree" aria-label="Components" className="overflow-auto rounded-control border border-border py-0.5">
          {rows.map((r, j) => (
            <li key={r.key} role="treeitem" aria-expanded={r.entry ? undefined : r.open} aria-selected={j === i}>
              <button type="button" onClick={() => (setSel(r.key), r.entry || toggle(r))} onDoubleClick={() => r.entry && pick(r.entry)}
                style={{ paddingLeft: 6 + r.depth * 14 }}
                className={cn("flex h-[24px] w-full items-center gap-1.5 pr-2 text-left text-xs", j === i ? "bg-menu-highlight text-text-strong" : "text-text", r.loading && "text-text-tertiary")}>
                {!r.entry && !r.loading && <span className="w-3 shrink-0 text-text-tertiary">{r.open ? "▾" : "▸"}</span>}
                {r.entry ? (
                  <>
                    <span className="min-w-0 flex-1 truncate font-mono">{r.label}</span>
                    {r.entry.kind !== "SYMBOL" && <span className="shrink-0 font-mono text-2xs text-text-tertiary">{r.entry.kind.toLowerCase()}</span>}
                  </>
                ) : (
                  <>
                    <span className={cn("min-w-0 flex-1 truncate", !r.loading && r.depth === 0 && "font-medium")}>{r.label}</span>
                    {r.count != null && <span className="shrink-0 text-2xs text-text-tertiary">{r.count}</span>}
                  </>
                )}
              </button>
            </li>
          ))}
          {!rows.length && <li className="p-3 text-xs text-text-tertiary">{q ? "Nothing found." : "No parts."}</li>}
        </ul>
        <div className="min-w-0 overflow-auto rounded-control border border-border bg-surface-raised p-2">
          {cur ? (
            <>
              <div className="font-mono text-sm text-text-strong">{cur.name}</div>
              <div className="text-2xs text-text-tertiary">
                {cur.kind === "SYMBOL" ? `symbol${cur.source ? ` · ${cur.source}` : ""}` : `${cur.kind === "SUBCKT" ? "subcircuit" : `${cur.kind} model`} · ${cur.source} · ${cur.symbol ? `placed as ${cur.symbol.replace("subckt:", "box ")}` : "no symbol for this model type: use it via a directive"}`}
              </div>
              {cur.symbol && <SymbolPreview name={cur.symbol} hi={hi} />}
              {text && CURVE_KINDS.includes(cur.kind.toUpperCase()) && <CurvePreview name={cur.name} text={text} />}
              {cur.pins.length > 0 && (
                <div className="mt-1 flex flex-wrap items-center gap-1 text-2xs text-text-secondary">
                  pins:
                  {cur.pins.map((p, k) => (
                    <span key={k} onMouseEnter={() => setHi(k)} onMouseLeave={() => setHi(null)}
                      className={cn("rounded-control border px-1 font-mono", hi === k ? "border-selection bg-selection-soft text-text-strong" : "border-border")}>{p || k + 1}</span>
                  ))}
                </div>
              )}
              {cur.kind === "SYMBOL" && ((d) => d?.spice_line && <div className="mt-1 font-mono text-2xs text-text-secondary">{d.spice_line}</div>)(lib[symKey(cur.name)])}
              {cur.file && <div className="mt-1 truncate text-2xs text-text-tertiary" title={cur.file}>{cur.file}</div>}
              {text && <pre className="mt-2 font-mono text-2xs leading-4 whitespace-pre-wrap text-text">{text.length > 6000 ? text.slice(0, 6000) + "\n…" : text}</pre>}
            </>
          ) : <div className="text-xs text-text-tertiary">{row ? "Open a group: double-click or Enter places a part." : "No selection"}</div>}
        </div>
      </div>
    </Modal>
  );
}

/** The model kinds whose characteristic curves the preview draws (curves.rs). */
const CURVE_KINDS = ["D", "NPN", "PNP", "LPNP", "NMOS", "PMOS", "VDMOS", "NJF", "PJF"];
interface Curves { x: string; y: string; curves: { label: string; x: number[]; y: number[] }[] }
/** Curves by model name and text while the dialog is open (a library edited: computed again; a failure is asked again). */
const curveCache = new Map<string, Curves>();

/** A model's characteristic curves: a diode's I(V), a transistor's output curves per base current or
 *  gate voltage; computed by a process of its own (model_curve), so a simulation's results stay. */
function CurvePreview({ name, text }: { name: string; text: string }) {
  const key = `${name}\n${text}`;
  const [got, setGot] = useState<Curves | string | undefined>(curveCache.get(key));
  useEffect(() => {
    let live = true;
    setGot(curveCache.get(key));
    if (curveCache.has(key)) return;
    // (arrow keys run through the list: only the part rested on is computed)
    const t = setTimeout(() => {
      void invoke<Curves>("model_curve", { name }).then((c) => c, (e) => String(e)).then((c) => {
        if (typeof c !== "string") curveCache.set(key, c);
        if (live) setGot(c);
      });
    }, 250);
    return () => ((live = false), clearTimeout(t));
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  if (got === undefined) return <div className="my-1 grid h-36 place-items-center text-2xs text-text-tertiary">computing its curves…</div>;
  if (typeof got === "string") return <div className="my-1 text-2xs text-text-tertiary">no curves: {got}</div>;
  const [w, h, l, b] = [320, 150, 46, 18]; // (left and bottom: the axes' numbers)
  const xmax = Math.max(...got.curves.flatMap((c) => c.x), 1e-12), ymax = Math.max(...got.curves.flatMap((c) => c.y), 1e-12);
  const px = (x: number) => l + (x / xmax) * (w - l - 8), py = (y: number) => h - b - (y / ymax) * (h - b - 16); // (above: the top curve's label)
  const unit = (axis: string) => (/V/.test(axis) ? "V" : "A");
  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="my-1 h-40 w-full" aria-label={`curves of ${name}`}>
      <g className="stroke-[var(--border-control)]" strokeWidth={1}>
        <line x1={l} y1={h - b} x2={w - 8} y2={h - b} />
        <line x1={l} y1={16} x2={l} y2={h - b} />
      </g>
      <g className="fill-[var(--text-tertiary)]" fontSize={9}>
        <text x={l} y={h - 4} textAnchor="middle">0</text>
        <text x={w - 8} y={h - 4} textAnchor="end">{si(xmax, unit(got.x), 2)}</text>
        <text x={w / 2} y={h - 4} textAnchor="middle">{got.x}</text>
        <text x={l - 3} y={19} textAnchor="end">{si(ymax, unit(got.y), 2)}</text>
        <text x={l - 3} y={(h - b) / 2} textAnchor="end">{got.y}</text>
      </g>
      {got.curves.map((c, k) => {
        const end = c.x.length - 1;
        return (
          <g key={k}>
            <polyline fill="none" className="stroke-[var(--selection)]" strokeWidth={1.4} points={c.x.map((x, j) => `${px(x).toFixed(1)},${py(c.y[j]).toFixed(1)}`).join(" ")} />
            {c.label && end >= 0 && <text x={px(c.x[end]) - 2} y={py(c.y[end]) - 3} fontSize={8} textAnchor="end" className="fill-[var(--text-tertiary)]">{c.label}</text>}
          </g>
        );
      })}
    </svg>
  );
}

/** A symbol drawn as it is placed (unturned), its pins marked and named; pin `hi` highlighted. */
function SymbolPreview({ name, hi }: { name: string; hi: number | null }) {
  const def = useS((s) => s.lib[symKey(name)]);
  const [missing, setMissing] = useState("");
  useEffect(() => {
    // (a library subcircuit's box, a symbol not loaded yet: loaded as placing loads it)
    if (def) return;
    const t = setTimeout(() => void loadSymbols([{ t: "sym", sym: name, x: 0, y: 0, rot: "R0", attrs: {} }]).then(() => useS.getState().lib[symKey(name)] || setMissing(name), () => setMissing(name)), 150);
    return () => clearTimeout(t);
  }, [name, def]);
  if (!def) return <div className="my-2 grid h-40 place-items-center text-2xs text-text-tertiary">{missing === name ? `no symbol ${name}` : "…"}</div>;
  const it: Extract<Item, { t: "sym" }> = { t: "sym", sym: def.name, x: 0, y: 0, rot: "R0", attrs: {} };
  const [x0, y0, x1, y1] = symBox(it, def), pad = 28;
  const anchor = { left: "end", right: "start", top: "middle", bottom: "middle" } as const;
  return (
    <svg viewBox={`${x0 - pad} ${y0 - pad} ${x1 - x0 + 2 * pad} ${y1 - y0 + 2 * pad}`} className="my-2 h-44 w-full text-text-strong" aria-label={`symbol ${def.name}`}>
      <g fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round">{def.shapes.map(([k, p], j) => shapeEl(k, p, j))}</g>
      <SymTexts def={def} it={it} />
      {def.pins.map((p, k) => {
        const side = pinSide(def, p), on = hi === k;
        const [dx, dy] = { left: [-5, 0], right: [5, 0], top: [0, -6], bottom: [0, 12] }[side];
        return (
          <g key={k} className={on ? "fill-[var(--selection)]" : "fill-[var(--text-tertiary)]"}>
            <circle cx={p.x} cy={p.y} r={on ? 4.5 : 2.5} />
            {p.name && <text x={p.x + dx} y={p.y + dy} fontSize={9} textAnchor={anchor[side]} dominantBaseline={side === "left" || side === "right" ? "middle" : "auto"}>{p.name}</text>}
          </g>
        );
      })}
    </svg>
  );
}

/** Library folders: found on this computer (LTspice, Micro-Cap 12; listed switched off), added by the user, or unpacked from Micro-Cap 12's CD archive. */
function Sources({ start }: { start?: "add" | "microcap" }) {
  const [list, setList] = useState<LibSource[]>([]);
  const [busy, setBusy] = useState("");
  useEffect(() => void invoke<LibSource[]>("library_sources").then(setList), []);
  const started = useRef(false); // once (StrictMode runs effects twice in development)
  useEffect(() => {
    if (started.current || !start) return;
    started.current = true;
    void (start === "add" ? add() : microcap());
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const save = async (next: LibSource[]) => {
    setList(next);
    await invoke("library_set_sources", { sources: next }).catch((e) => setBusy(String(e))); // (every window then reloads its parts)
  };
  const add = async () => {
    const dir = await open({ directory: true, multiple: false });
    // the list as stored (the shown one may not have loaded yet)
    if (typeof dir === "string") await save([...(await invoke<LibSource[]>("library_sources")), { name: dir.split(/[\\/]/).pop() || dir, path: dir, enabled: true }]);
  };
  const microcap = async () => {
    // (the archive the user has: nomospice downloads nothing; one listed already is ticked there)
    const zip = await open({ multiple: false, filters: [{ name: "Micro-Cap 12 CD archive", extensions: ["zip"] }] });
    if (typeof zip !== "string") return;
    setBusy("Unpacking the Micro-Cap 12 library…");
    try {
      setList(await invoke<LibSource[]>("library_unpack_microcap", { zip }));
      setBusy("");
    } catch (e) {
      setBusy(`Unpacking failed: ${e}`);
    }
  };
  const hasMc = list.some((s) => /micro-cap/i.test(s.name));
  return (
    <>
      <p className="text-xs text-text-secondary">
        Models (<code>.model</code>) and subcircuits (<code>.subckt</code>) in these folders are searchable in the component library and
        are pulled into the netlist automatically when a part uses them. Earlier entries win when names repeat.
      </p>
      <ul className="divide-y divide-border rounded-control border border-border">
        {list.map((s, j) => (
          <li key={s.path} className="flex items-center gap-2 px-2 py-1.5 text-xs">
            <input type="checkbox" checked={s.enabled} onChange={(e) => save(list.map((x, k) => (k === j ? { ...x, enabled: e.target.checked } : x)))} />
            <span className="w-36 shrink-0 truncate text-text-strong">{s.name}</span>
            <span className="min-w-0 flex-1 truncate font-mono text-2xs text-text-tertiary" title={s.path}>{s.path}</span>
            <Button type="button" size="sm" variant="ghost" onClick={() => save(list.filter((_, k) => k !== j))}>Remove</Button>
          </li>
        ))}
        {!list.length && <li className="p-2 text-xs text-text-tertiary">No libraries yet.</li>}
      </ul>
      <div className="flex flex-wrap gap-2">
        <Button type="button" onClick={add}>Add folder…</Button>
        {!hasMc && <Button type="button" onClick={microcap} disabled={!!busy && busy.startsWith("Unpacking the")}>Micro-Cap 12 library from mc12cd.zip…</Button>}
      </div>
      {!hasMc && (
        <p className="text-2xs text-text-tertiary">
          Micro-Cap 12 is freeware (Spectrum Software, 2019): choose its CD archive, mc12cd.zip, and its LIBRARY folder (about
          45,000 models and subcircuits) is unpacked for local use. Its models come with their makers' terms, in the files' headers.
        </p>
      )}
      {busy && <p className={cn("text-xs", busy.startsWith("Unpacking failed") ? "text-status-danger" : "text-text-secondary")}>{busy}</p>}
    </>
  );
}

function TraceDialog() {
  const run = useS((s) => s.sim?.run);
  const nl = useS((s) => s.sim?.netlist);
  const ac = !!run?.plot.startsWith("ac");
  // (the two-port quantities of a .net: of an .ac result, those it can write out; once per run)
  const twoPort = useMemo(() => (ac && nl ? (NET_DIRECTIVE.exec(nl.text)?.slice(2, 3) ?? []).flatMap((s) => ["S21", "S11", "Zin"].map((f) => `${f}(${s})`)).filter((e) => twoPortIn(e, nl) !== e) : []), [ac, nl]);
  const vectors = run?.vectors ?? [];
  const noise = !!run?.plot.startsWith("noise"); // spectra, no node voltages: plain names
  const raw = noise || !!run?.plot.startsWith("sens"); // sensitivities: no node voltages either
  const items = useS((s) => s.items);
  // .noise <output> <source> ...: onoise is in the output's unit, inoise in the source's
  const nz = items.flatMap((it) => (it.t === "text" && it.directive ? it.text.split("\n") : [])).map((l) => tokens(l.trim())).find((t) => /^\.noise$/i.test(t[0] ?? ""));
  const noiseUnit = (e: string) => (/^inoise/i.test(e) ? (/^i/i.test(nz?.[2] ?? "") ? "A" : "V") : /^i\(/i.test(nz?.[1] ?? "") ? "A" : "V") + "/√Hz";
  const [expr, setExpr] = useState("");
  // (a Modelica run: its variables by their names, `tank.level`, and arithmetic over them; no node voltages)
  const mo = isModelicaDoc(useS.getState().path);
  const submit = () => {
    const e = expr.trim();
    close();
    // the unit by dimensional analysis (V·A = W, V/A = Ω; none rather than a wrong one); a plain
    // vector name: a node is volts, a branch or device current amperes. ngspice ph()/cph()/vp()
    // are in radians.
    const vectorUnit = (n: string) => {
      const v = vectors.find((x) => x.toLowerCase() === n.toLowerCase());
      // (a device parameter @m1[gm] … has a unit of its own: none rather than a wrong one)
      // (a part current by name, Ig(M1): amperes)
      return !v ? "" : v === run?.scale ? xUnitOf(v) : /#branch$|^@.*\[i\]$|^I\w*\(.*\)$/i.test(v) ? "A" : v.startsWith("@") ? "" : "V";
    };
    const f = e.match(/^(\w+)\((.*)\)$/);
    const unit = f && /^v?db$/i.test(f[1]) ? "dB" : f && /^(c?ph|vp)$/i.test(f[1]) ? "rad"
      : noise ? ((a) => (a === run?.scale ? xUnitOf(a) : /^\w+$/.test(a) ? noiseUnit(a) : ""))(f && /^(mag|vm|real|re|abs)$/i.test(f[1]) ? f[2] : e) // (a spectrum, or a magnitude of one)
      : raw ? "" : ((u) => (u === "W" && run?.plot.startsWith("ac") && !POWER_ANY.test(e) ? "VA" : u))(exprUnit(nl ? powersIn(funcsIn(e, nl.text), nl) : e, vectorUnit, xUnitOf(run?.scale ?? ""))); // (V·I in .ac: complex, VA; P() is watts, from a later .tran; .func, S21(V1) … as written out)
    // (a Modelica run: the unit its classes give, as the Variables panel has it)
    if (e) addTrace(e, e, isModelicaDoc(useS.getState().path) ? useS.getState().sim?.units?.[e] ?? "" : unit);
  };
  return (
    <Modal title="Add Trace" onSubmit={submit}>
      <Field label="Expression" hint={mo ? "a variable of the model by its name, or arithmetic over them, e.g. tank.level · tank.T - 273.15 · lic101.Y/100"
        : "ngspice syntax and part currents, e.g. V(out)-V(in) · I(R1)-I(R2) · Ib(Q1) · P(R1)+P(R2) · db(V(out))"}>
        <input data-autofocus list="vectors" className={FIELD} value={expr} onChange={(e) => setExpr(e.target.value)} />
      </Field>
      <datalist id="vectors">
        {/* (.net I(R1) V1: its two-port quantities) */}
        {twoPort.map((e) => <option key={e} value={e} />)}
        {vectors.filter((v) => v !== run?.scale).map((v) => (
          <option key={v} value={raw || mo ? v : /^[\w+\-.]+#branch$/.test(v) ? `i(${v.replace("#branch", "")})` : /^[\w+\-.]+$/.test(v) ? vexpr(v) : v} />
        ))}
      </datalist>
    </Modal>
  );
}

/** What a search finds in an item: the fields it is known by (each searched on its own, plus the
 *  row as listed, so "R1 10k" finds "R1  10k"), and how it is listed. */
function findable(it: Item): { fields: string[]; shown: string; kind: string } | null {
  if (it.t === "sym") {
    const a = it.attrs, kind = /^subckt:/i.test(it.sym) ? it.sym : it.sym.split(/[\\/]/).pop()!; // (the symbol's name, not its library's folders; a subckt: name whole)
    const shown = [a.InstName, a.Value].filter(Boolean).join("  ") || kind;
    // (every attribute: SpiceModel, Prefix …; and the row as listed, "R1  10k")
    return { fields: [...Object.values(a), kind, shown].filter(Boolean), shown, kind };
  }
  if (it.t === "flag") return it.name === "0" ? null : { fields: [it.name], shown: it.name, kind: "net label" }; // (grounds: everywhere, found by every 0)
  if (it.t === "text") return it.text.trim() ? { fields: [it.text], shown: it.text.split("\n").find((l) => l.trim())!, kind: it.directive ? "directive" : "comment" } : null;
  return null;
}

/** Find parts (name, value, model), net labels and texts: click one to select it and bring it into
 *  view, Enter for all of them. */
type UaNode = { id: string; name: string; parent: string; variable: boolean; kind: string; dir: string; digital: boolean };
/** A name as it is compared: without quotes, in one case (a PLC's "V101_Y" is the signal V101_Y). */
const plain = (n: string) => n.replace(/"/g, "").trim().toLowerCase();
type CouplingSignal = { name: string; input: boolean; kind: string };
/** Whether `u` is a pn-device-sim's address: http(s)://, or no scheme (http:// is put in front). */
const pnAddress = (u: string) => (u.includes("://") ? /^https?:\/\/[^\s/:]\S*$/ : /^[^\s/:]\S*$/).test(u);
const NUMBER = /^(S?Byte|U?Int(16|32|64)|Float|Double)$/, INTEGER = /^(S?Byte|U?Int(16|32|64))$/;
/** A channel's or variable's type, roughly: a PROFINET channel's DI, DO (digital), AI, AO (analog, its unit);
 *  an OPC UA variable's value type. */
const nodeType = (pn: boolean, n: UaNode) => !pn ? n.kind
  : `${n.digital ? "D" : "A"}${n.dir === "in" ? "I" : "O"}${!n.digital && n.kind && n.kind !== "normalized" && n.kind !== "raw" ? " " + n.kind : ""}`;
/** Whether `n` can be signal `g`'s. PROFINET: an output channel (the PLC writes it) for the model's input, an
 *  input channel for its output; digital for a Bool, analog else. OPC UA: a Boolean or an integer variable
 *  (0, 1) for a Bool, a number else (which way it goes the server does not say). */
const fits = (pn: boolean, g: CouplingSignal, n: UaNode) => {
  if (!n.variable) return false;
  const bool = g.kind === "Bool";
  if (pn) return n.dir === (g.input ? "out" : "in") && n.digital === bool;
  // (a variable whose value could not be read has no type to go by: not refused; a String's is)
  return !n.kind || (bool ? n.kind === "Boolean" || INTEGER.test(n.kind) : NUMBER.test(n.kind));
};
/** Why `n` cannot be signal `g`'s, in words. */
const misfit = (pn: boolean, g: CouplingSignal, n: UaNode) => pn
  ? `${g.name} is the model's ${g.input ? "input" : "output"} (${g.kind}): it takes ${g.input ? "an output" : "an input"} channel, ${g.kind === "Bool" ? "digital" : "analog"}; ${n.id} is ${nodeType(pn, n)}`
  : `${g.name} (${g.kind}) takes ${g.kind === "Bool" ? "a Boolean or an integer" : "a number"}; ${n.id} is ${n.kind}`;

/** The model's signals beside the server's address space (PROFINET: the stations' channels): a
 *  click on a variable gives it to the selected signal; a folder's variables are matched by name. */
function CouplingSignals({ c, pn, nodes, setNodes }: { c: Coupling; pn: boolean; nodes: Record<string, string>; setNodes: (n: Record<string, string>) => void }) {
  const signals: CouplingSignal[] = useMemo(() => useS.getState().items.flatMap((it) => ((g) => (g && it.t === "sym" && it.attrs.InstName ? [{ name: it.attrs.InstName, input: g.input, kind: signalKind(g) }] : []))(it.t === "sym" ? signalOf(it.sym) : null)), []);
  const [sel, setSel] = useState(signals[0]?.name ?? "");
  // (the server's nodes by the node they are below; "": below Objects)
  const [tree, setTree] = useState<Record<string, UaNode[]>>({});
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  // (what is being dragged: a signal onto a variable, or a variable onto a signal)
  const [drag, setDrag] = useState<{ signal?: string; node?: UaNode } | null>(null);
  const where = pn ? "stations" : "server";
  const signal = (name?: string) => signals.find((g) => g.name === name);
  // (the nodes the browsing has found, by their ids: to check a typed one)
  const byId = useMemo(() => new Map(Object.values(tree).flat().map((n) => [n.id, n])), [tree]);
  // (what each of the model's outputs writes, its own node id or the template's: one output a variable)
  const target = (g: CouplingSignal, m = nodes) => m[g.name]?.trim() || (pn ? "" : c.template.replace("{name}", g.name));
  const writers = useMemo(() => {
    const m = new Map<string, string[]>();
    for (const g of signals) if (!g.input && target(g)) m.set(target(g), [...(m.get(target(g)) ?? []), g.name]);
    return m;
  }, [signals, nodes, pn, c.template]); // eslint-disable-line react-hooks/exhaustive-deps
  const writer = (id: string, not: string) => writers.get(id)?.find((n) => n !== not);
  const args = { url: c.url.trim(), login: c.user ? [c.user, c.password ?? ""] : null, secure: !!c.secure };
  useEffect(() => () => void (pn || invoke("opcua_browse_end").catch(() => {})), [pn]);
  // (a pn-device-sim's stations at once, once its address has stood still for 0.4 s: local and quick; an
  // OPC UA server's on Browse, it may want a login. An answer to an address typed over is dropped)
  const asked = useRef(0);
  useEffect(() => {
    const url = (pn ? c.pn : c.url)?.trim() ?? "";
    // (another address: the stations or variables of the one before are not this one's)
    const k = ++asked.current;
    setTree({});
    setOpen({});
    setNote(""); // (the old address's error not left standing)
    // (one asked before and now dropped ends no wait: so none is left waiting)
    setBusy(false);
    if (!pn || !pnAddress(url)) return;
    const stale = () => k !== asked.current;
    const t = setTimeout(() => void load(null, 1, stale).then((got) => !stale() && got && setTree({ "": got })), 400);
    return () => clearTimeout(t);
  }, [pn, c.pn, c.url]); // eslint-disable-line react-hooks/exhaustive-deps
  // (`stale`: an address typed over since it was asked: its answer, its error, its end say nothing)
  const load = async (node: string | null, depth = 1, stale = () => false) => {
    if (stale()) return null; // (a wait ended by Browse before it began: none begun)
    setBusy(true);
    setNote("");
    try {
      return await invoke<UaNode[]>(pn ? "profinet_browse" : "opcua_browse", pn ? { url: c.pn?.trim() ?? "", node } : { ...args, node, depth });
    } catch (e) {
      return stale() || setNote(String(e)), null;
    } finally {
      if (!stale()) setBusy(false);
    }
  };
  // (an answer to an address typed over since: dropped)
  const fresh = () => ((k) => () => k !== asked.current)(asked.current);
  const browse = async (node: UaNode | null) => {
    const key = node?.id ?? "";
    if (node && open[key]) return setOpen({ ...open, [key]: false });
    const stale = fresh();
    const got = tree[key] ?? (await load(node?.id ?? null, 1, stale));
    if (got && !stale()) setTree((t) => ({ ...t, [key]: got })), setOpen((o) => ({ ...o, [key]: true }));
  };
  const assign = (n: UaNode, to = sel) => {
    const g = signal(to);
    if (!g) return;
    if (!fits(pn, g, n)) return setNote(misfit(pn, g, n));
    // (one variable or input channel written by two of the model's outputs: the other side would read either)
    const other = !g.input && writer(n.id, g.name);
    if (other) return setNote(`${n.id} is ${other}'s already: one of the model's outputs writes it`);
    setNote("");
    setNodes({ ...nodes, [g.name]: n.id });
    // (on to the next signal without a variable of its own)
    const next = to === sel && signals.find((s) => s.name !== to && !nodes[s.name]);
    if (next) setSel(next.name);
  };
  const match = async (folder: UaNode | null) => {
    const stale = fresh();
    const all = await load(folder?.id ?? null, 4, stale);
    if (!all || stale()) return;
    const by = new Map(all.filter((n) => n.variable).map((n) => [plain(n.name), n]));
    // (only where the type fits; one output a variable, as the assignments stand after this matching)
    const found: Record<string, string> = Object.fromEntries(signals.flatMap((g) => ((n) => (n && fits(pn, g, n) ? [[g.name, n.id]] : []))(by.get(plain(g.name)))));
    const after = { ...nodes, ...found };
    for (const g of signals) if (!g.input && found[g.name] && signals.some((o) => o.name !== g.name && !o.input && target(o, after) === found[g.name])) delete found[g.name];
    setNodes({ ...nodes, ...found });
    setNote(`${Object.keys(found).length} of ${signals.length} signals found by name among ${by.size} variables${all.length >= 5000 ? " (the first 5000 nodes)" : ""}`);
  };
  // (the signal the tree is judged for: the dragged one, else the selected one)
  const judged = signal(drag?.signal ?? sel);
  const rows = (parent: string, depth: number): React.ReactNode => (tree[parent] ?? []).map((n) => {
    // (a variable that cannot be that signal's: dimmed, no drop)
    const g = judged, off = n.variable && !!g && !fits(pn, g, n);
    return (
    <div key={n.id}>
      <div className={cn("flex items-center gap-1 pr-1 hover:bg-surface-hover", off && "opacity-40")} style={{ paddingLeft: 4 + depth * 12 }}
        draggable={n.variable} onDragStart={(e) => (e.dataTransfer.setData("text/plain", n.id), setDrag({ node: n }))} onDragEnd={() => setDrag(null)}
        onDragOver={(e) => { const d = signal(drag?.signal); if (d && fits(pn, d, n)) e.preventDefault(); }}
        onDrop={(e) => { e.preventDefault(); if (drag?.signal) assign(n, drag.signal); setDrag(null); }}>
        {pn && n.variable ? <span className="w-4 shrink-0" /> /* (a station's channel: nothing below it) */
          : <button type="button" aria-expanded={!!open[n.id]} aria-label={`${open[n.id] ? "Close" : "Open"} ${n.name}`} onClick={() => void browse(n)} className="w-4 shrink-0 text-2xs text-text-tertiary">{open[n.id] ? "▾" : "▸"}</button>}
        {n.variable
          ? <button type="button" title={g && off ? misfit(pn, g, n) : `${n.id}: give it to ${sel || "the selected signal"} (or drag it onto a signal)`} onClick={() => assign(n)} className={cn("min-w-0 flex-1 truncate text-left font-mono text-xs text-text-strong", off && "cursor-not-allowed")}>{n.name}</button>
          : <button type="button" title={n.id} onClick={() => void browse(n)} className="min-w-0 flex-1 truncate text-left text-xs text-text">{n.name}</button>}
        {n.variable ? <span className="shrink-0 rounded-sm bg-surface-hover px-1 font-mono text-2xs text-text-secondary">{nodeType(pn, n)}</span>
          : !pn && <button type="button" title="Give the signals the variables of their names below this folder" onClick={() => void match(n)} className="shrink-0 text-2xs text-text-tertiary hover:text-text-strong">match names</button>}
      </div>
      {open[n.id] && rows(n.id, depth + 1)}
    </div>
    );
  });
  if (!signals.length) return <p className="text-xs text-text-tertiary">This diagram has no signals yet: place Input and Output connectors (Interfaces) for what the PLC sets and reads.</p>;
  return (
    <div className="grid grid-cols-2 gap-2">
      <div className="min-w-0">
        <div className="mb-1 flex text-2xs font-medium text-text-secondary">
          <span className="flex-1">Signals of the model · their {pn ? "channels on the stations" : "variables on the server"}</span>
          <span className="font-normal text-text-tertiary">{signals.filter((g) => nodes[g.name]?.trim()).length} of {signals.length} {pn ? "coupled" : "with a node id of their own"}</span>
        </div>
        <div className="max-h-56 overflow-y-auto rounded-control border border-border">
          {signals.map((g) => {
            // (while a variable is dragged: the signals it cannot be dimmed; a typed id the browsing knows, checked)
            const own = nodes[g.name]?.trim() ?? "", typed = byId.get(own), off = !!drag?.node && !fits(pn, g, drag.node);
            const twice = !g.input && writer(target(g), g.name);
            const bad = (typed && !fits(pn, g, typed)) || !!twice;
            return (
            <div key={g.name} role="row" aria-selected={sel === g.name} onClick={() => setSel(g.name)} className={cn("flex items-center gap-1 px-1 py-0.5", sel === g.name && "bg-selection-soft", off && "opacity-40")}
              onDragOver={(e) => { if (drag?.node && fits(pn, g, drag.node)) e.preventDefault(); }} onDrop={(e) => { e.preventDefault(); if (drag?.node) assign(drag.node, g.name); setDrag(null); }}>
              <span draggable onDragStart={(e) => (e.dataTransfer.setData("text/plain", g.name), setSel(g.name), setDrag({ signal: g.name }))} onDragEnd={() => setDrag(null)}
                className="w-28 shrink-0 cursor-grab truncate font-mono text-xs text-text-strong" title={`${g.name}: ${g.input ? "read from the" : "written to the"} ${where}, ${g.kind}; drag it onto ${pn ? "a channel" : "a variable"}`}>{g.input ? "← " : "→ "}{g.name}</span>
              <span className="w-8 shrink-0 rounded-sm bg-surface-hover px-1 text-center font-mono text-2xs text-text-secondary">{g.kind === "Bool" ? "bool" : g.kind === "Integer" ? "int" : "real"}</span>
              <input aria-label={`${pn ? "Channel" : "Node id"} of ${g.name}`} value={nodes[g.name] ?? ""} placeholder={pn ? "not coupled" : c.template.replace("{name}", g.name)} onFocus={() => setSel(g.name)} onChange={(e) => setNodes({ ...nodes, [g.name]: e.target.value })} spellCheck={false}
                title={twice ? `${target(g)} is ${twice}'s too: one of the model's outputs writes it` : bad && typed ? misfit(pn, g, typed) : undefined}
                className={cn("h-5 min-w-0 flex-1 rounded-control border bg-surface-panel px-1 font-mono text-2xs text-text", bad ? "border-status-danger" : "border-border-control")} />
              <button type="button" aria-label={`Uncouple ${g.name}`} title={nodes[g.name] ? `${g.name}: uncoupled` : undefined} disabled={!nodes[g.name]} onClick={(e) => (e.stopPropagation(), setNodes(Object.fromEntries(Object.entries(nodes).filter(([k]) => k !== g.name))))}
                className="w-4 shrink-0 text-2xs text-text-tertiary hover:text-text-strong disabled:invisible">×</button>
            </div>
            );
          })}
        </div>
        <p className="mt-1 text-2xs text-text-tertiary">{pn ? "← an output channel (the PLC writes it) into the model's input, → the model's output to an input channel (the PLC reads it). Empty: not coupled." : "← read from the server into the model, → written to it. Empty: the node id the template gives."}</p>
      </div>
      <div className="min-w-0">
        <div className="mb-1 flex items-center gap-2 text-2xs font-medium text-text-secondary">
          {pn ? "Stations" : "Server"}
          <Button type="button" disabled={busy} onClick={() => ((stale) => void (setTree({}), setOpen({}), setBusy(false), (pn ? Promise.resolve() : invoke("opcua_browse_end").catch(() => {})).then(() => load(null, 1, stale)).then((got) => got && !stale() && setTree({ "": got }))))((++asked.current, fresh()))}>{busy ? "…" : tree[""] ? "Browse again" : "Browse"}</Button>
          {tree[""] && !pn && <button type="button" onClick={() => void match(null)} className="text-text-tertiary hover:text-text-strong">match names everywhere</button>}
        </div>
        <div className="max-h-56 min-h-24 overflow-y-auto rounded-control border border-border py-0.5">
          {tree[""] ? rows("", 0) : <div className="px-2 py-1 text-2xs text-text-tertiary">Browse the {pn ? "stations' channels" : "server's variables"}: a click on one gives it to the selected signal; or drag either onto the other. Only what fits: {pn ? "an output channel for the model's input, an input channel for its output, digital for a bool, analog else" : "a Boolean for a bool, a number else"}.</div>}
        </div>
        {note && <p className={cn("mt-1 text-2xs", /^\d/.test(note) ? "text-text-secondary" : "text-status-danger")}>{note}</p>}
      </div>
    </div>
  );
}

/** A Modelica run's couplings, each on or off, side by side (fabelica#39): fabelica as an OPC UA server,
 *  as an OPC UA client of a PLC, PROFINET (the stations of a pn-device-sim), MQTT (the model's MQTT
 *  blocks' broker, fabelica#40). */
function CouplingDialog() {
  const [c, setC] = useState(useS.getState().coupling);
  const [nodes, setNodes] = useState<Record<string, string>>(c.nodes ?? {});
  const [channels, setChannels] = useState<Record<string, string>>(c.channels ?? {});
  const trimmed = (m: Record<string, string>) => Object.fromEntries(Object.entries(m).flatMap(([n, id]) => (id.trim() ? [[n, id.trim()]] : [])));
  const port = Number(c.port), bad = c.server && !(Number.isInteger(port) && port > 0 && port < 65536) ? "a port from 1 to 65535"
    : c.client && !/^opc\.tcp:\/\/\S+$/.test(c.url.trim()) ? "an address like opc.tcp://192.168.0.1:4840"
    : c.client && !c.template.includes("{name}") ? "{name} stands for the signal's name"
    : c.profinet && !pnAddress(c.pn?.trim() ?? "") ? "an address like http://127.0.0.1:8099"
    : c.mqtt && !/^((mqtts?|tcp|ssl):\/\/)?([^\s/:[\]]+|\[[\da-fA-F:.]+\])(:\d{1,5})?\/?$/.test(c.broker?.trim() ?? "") ? "mqtt: an address like mqtt://127.0.0.1:1883" : undefined;
  // (an input a channel and a node of its own both feed: the run couples neither client then; said here first)
  const both = c.client && c.profinet ? Object.keys(trimmed(channels)).filter((n) => trimmed(nodes)[n] && useS.getState().items.some((it) => it.t === "sym" && it.attrs.InstName === n && signalOf(it.sym)?.input)) : [];
  const section = (on: boolean, set: (on: boolean) => void, title: string, hint: string) => (
    <label className="flex items-start gap-2 border-t border-border pt-3 text-xs text-text first:border-t-0 first:pt-0">
      <input type="checkbox" className="mt-0.5" checked={on} onChange={(e) => set(e.target.checked)} />
      <span><span className="font-medium text-text-strong">{title}</span> <span className="text-2xs text-text-tertiary">{hint}</span></span>
    </label>
  );
  // (a login and its encryption: the server's, its clients'; the client's, the PLC's)
  const login = (user: string | undefined, password: string | undefined, secure: boolean | undefined, set: (u: string, p: string, s: boolean) => void, server: boolean) => <>
    <div className="grid grid-cols-2 gap-2">
      <Field label="User" hint={server ? "a client must log in as this user; empty: anonymous" : "empty: anonymous"}>
        <input className={FIELD} value={user ?? ""} onChange={(e) => set(e.target.value, password ?? "", !!secure)} spellCheck={false} autoComplete="off" />
      </Field>
      <Field label="Password" hint="kept until fabelica quits: in no file">
        <input type="password" disabled={!user} className={FIELD} value={password ?? ""} onChange={(e) => set(user ?? "", e.target.value, !!secure)} autoComplete="off" />
      </Field>
    </div>
    <label className="flex items-center gap-2 text-xs text-text"><input type="checkbox" checked={!!secure} onChange={(e) => set(user ?? "", password ?? "", e.target.checked)} />{server ? "Signed and encrypted connections only (Basic256Sha256, fabelica's own certificate)" : "Signed and encrypted (Basic256Sha256)"}; the login's password then crosses the network encrypted</label>
    {!!user && !secure && <p className="text-2xs text-status-danger">Without encryption the password crosses the network readable: turn it on where the {server ? "clients" : "PLC"} can.</p>}
  </>;
  return (
    <Modal title="Coupling" wide="xl" onSubmit={() => !bad && (setCoupling({ ...c, port, url: c.url.trim(), template: c.template.trim(), nodes: trimmed(nodes), pn: c.pn?.trim(), channels: trimmed(channels), broker: c.broker?.trim(), clientId: c.clientId?.trim(), statusTopic: c.statusTopic?.trim() }), close())}>
      <p className="text-2xs text-text-secondary">Each coupling on or off, side by side. An input has one source: a PROFINET channel takes it from the OPC UA client&apos;s template, and the server&apos;s clients write only the inputs neither feeds (shown to them, read-only). MQTT takes no signals of the diagram&apos;s: the model&apos;s MQTT blocks name their topics.</p>
      {section(c.server, (server) => setC({ ...c, server }), "OPC UA server", "a PLC, a PLC simulator or an HMI connects to fabelica; the signals are ns=2;s=<name>")}
      {c.server && <>
        <div className="grid grid-cols-2 gap-2">
          <Field label="Port" hint={bad?.startsWith("a port") ? bad : undefined}><input className={FIELD} value={c.port} onChange={(e) => setC({ ...c, port: e.target.value as unknown as number })} /></Field>
          <Field label="Address" hint="where the PLC reaches this computer (its network's IP); empty: the default route's">
            <input className={FIELD} value={c.host ?? ""} placeholder="automatic" onChange={(e) => setC({ ...c, host: e.target.value })} spellCheck={false} autoComplete="off" />
          </Field>
        </div>
        {login(c.serverUser, c.serverPassword, c.serverSecure, (serverUser, serverPassword, serverSecure) => setC({ ...c, serverUser, serverPassword, serverSecure }), true)}
      </>}
      {section(c.client, (client) => setC({ ...c, client }), "OPC UA client", "fabelica connects to the PLC's server: reads the model's inputs from it and writes the model's outputs to it, every 100 ms")}
      {c.client && <>
        <Field label="Server address" hint={bad?.startsWith("an address like opc") ? bad : undefined}><input className={FIELD} value={c.url} onChange={(e) => setC({ ...c, url: e.target.value })} spellCheck={false} /></Field>
        <Field label="Node id of a signal without a variable of its own" hint={bad?.startsWith("{name}") ? bad : 'with {name} for the signal\'s name; a PLC\'s data block: ns=3;s="DB_Sim"."{name}"'}><input className={FIELD} value={c.template} onChange={(e) => setC({ ...c, template: e.target.value })} spellCheck={false} /></Field>
        {login(c.user, c.password, c.secure, (user, password, secure) => setC({ ...c, user, password, secure }), false)}
        <CouplingSignals c={c} pn={false} nodes={nodes} setNodes={setNodes} />
      </>}
      {section(c.profinet, (profinet) => setC({ ...c, profinet }), "PROFINET", "the PLC's IO: the stations of a pn-device-sim, each signal on its channel")}
      {c.profinet && <>
        <Field label="pn-device-sim address" hint={bad?.startsWith("an address like http") ? bad : "its page's address; the PLC connects to its stations as to IO devices"}><input className={FIELD} value={c.pn ?? ""} onChange={(e) => setC({ ...c, pn: e.target.value })} spellCheck={false} /></Field>
        <CouplingSignals c={c} pn nodes={channels} setNodes={setChannels} />
      </>}
      {section(!!c.mqtt, (mqtt) => setC({ ...c, mqtt }), "MQTT", "the broker of the model's MQTT blocks (Automation.MQTT: Subscribe, Publish, Connection), at any depth of the model")}
      {c.mqtt && <>
        <div className="grid grid-cols-2 gap-2">
          <Field label="Broker" hint={bad?.startsWith("mqtt:") ? bad.slice(6) : "mqtt://host:1883; mqtts://host:8883 encrypted (TLS), the broker's certificate checked"}>
            <input className={FIELD} value={c.broker ?? ""} onChange={(e) => setC({ ...c, broker: e.target.value })} spellCheck={false} autoComplete="off" />
          </Field>
          <Field label="Client ID" hint="empty: fabelica and a number of its own; two clients of one ID push each other out">
            <input className={FIELD} value={c.clientId ?? ""} placeholder="automatic" onChange={(e) => setC({ ...c, clientId: e.target.value })} spellCheck={false} autoComplete="off" />
          </Field>
          <Field label="User" hint="empty: anonymous">
            <input className={FIELD} value={c.mqttUser ?? ""} onChange={(e) => setC({ ...c, mqttUser: e.target.value })} spellCheck={false} autoComplete="off" />
          </Field>
          <Field label="Password" hint="kept until fabelica quits: in no file">
            <input type="password" disabled={!c.mqttUser} className={FIELD} value={c.mqttPassword ?? ""} onChange={(e) => setC({ ...c, mqttPassword: e.target.value })} autoComplete="off" />
          </Field>
        </div>
        {!!c.mqttUser && !/^(mqtts|ssl):/.test(c.broker?.trim() ?? "") && <p className="text-2xs text-status-danger">Without TLS the password crosses the network readable: mqtts:// where the broker can.</p>}
        <Field label="Status topic" hint="online (retained) once connected, offline at the run's end or as the broker loses it (its last will); empty: none">
          <input className={FIELD} value={c.statusTopic ?? ""} placeholder="none" onChange={(e) => setC({ ...c, statusTopic: e.target.value })} spellCheck={false} autoComplete="off" />
        </Field>
      </>}
      {both.length > 0 && <p className="text-2xs text-status-warning">⚠ {both.join(", ")}: fed by a PROFINET channel and by a node of {both.length === 1 ? "its" : "their"} own on the OPC UA client; an input has one source, so the run couples neither client: clear one.</p>}
      <p className="text-2xs text-text-tertiary">For a simulation on a lab network: OPC UA&apos;s certificates are not checked. The couplings start with the next run in Real time; they are kept in the diagram&apos;s folder (fabelica.json).</p>
    </Modal>
  );
}

/** A Modelica component: its name, its class's parameters (empty: the default), other modifiers. */
function MoEditDialog({ item }: { item: Extract<Item, { t: "sym" }> }) {
  const def = defOf(useS.getState().lib, item), params = def?.params ?? [];
  const [name, setName] = useState(item.attrs.InstName ?? "");
  const [init] = useState(() => splitMods(params, item.attrs.Modifiers ?? ""));
  const [vals, setVals] = useState(init.vals), [rest, setRest] = useState(init.rest);
  const items = useS.getState().items, out = editMo(items, item, name, params, vals, rest);
  const bad = typeof out === "string" ? out : undefined;
  const submit = () => {
    if (typeof out === "string") return;
    if (out !== items) commit(out); // (nothing changed: nothing written)
    close();
  };
  return (
    <Modal title={`${item.attrs.InstName} · ${item.sym.split(".").pop()}`} wide onSubmit={submit}>
      {def?.desc && <p className="text-xs text-text-secondary">{def.desc}</p>}
      <Field label="Name" hint={bad && !/brackets/.test(bad) ? bad : undefined}>
        <input data-autofocus className={FIELD} value={name} onChange={(e) => setName(e.target.value)} spellCheck={false} />
      </Field>
      {params.map(([n, dflt, desc]) => (
        <Field key={n} label={n} hint={desc}>
          <input className={FIELD} value={vals[n] ?? ""} placeholder={dflt} onChange={(e) => setVals({ ...vals, [n]: e.target.value })} spellCheck={false} />
        </Field>
      ))}
      <Field label="Other modifiers" hint={bad && /brackets/.test(bad) ? bad : "as Modelica writes them: start = 1, x(min = 0)"}>
        <input className={FIELD} value={rest} onChange={(e) => setRest(e.target.value)} spellCheck={false} />
      </Field>
    </Modal>
  );
}

function FindDialog() {
  const items = useS((s) => s.items);
  const [q, setQ] = useState("");
  const norm = (x: string) => x.toLowerCase().replace(/\s+/g, " "); // ("R1 10k" finds the row "R1  10k")
  // (once per schematic, not per keystroke)
  const all = useMemo(() => items.flatMap((it, i) => ((f) => (f ? [{ i, ...f, words: f.fields.map(norm) }] : []))(findable(it))), [items]);
  const hits = useMemo(() => {
    const t = norm(q.trim());
    return t ? all.filter((h) => h.words.some((w) => w.includes(t))) : [];
  }, [all, q]);
  const show = (idx: number[]) => {
    close();
    useS.setState({ sel: idx, tool: useS.getState().tool.k === "move" ? { k: "move" } : { k: "select" } }); // (not a part still being placed)
    setTimeout(() => window.dispatchEvent(new CustomEvent("nomospice:show", { detail: idx })));
  };
  return (
    <Modal title="Find" ok={hits.length > 1 ? `Select all ${hits.length}` : hits.length ? "Select" : "Close"} cancel={!!hits.length} onSubmit={() => (hits.length ? show(hits.map((h) => h.i)) : close())}>
      <Field label="Name, value or text" hint={q.trim() ? (hits.length ? undefined : "nothing found") : "a part's name or value (R1, 10k, BC547), a net label, a directive"}>
        <input data-autofocus className={FIELD} value={q} onChange={(e) => setQ(e.target.value)} spellCheck={false} />
      </Field>
      {!!hits.length && (
        <div className="flex max-h-[40vh] flex-col overflow-y-auto rounded-control border border-border">
          {hits.slice(0, 200).map((h) => (
            <button key={h.i} type="button" className="flex items-baseline gap-2 px-2 py-1 text-left text-xs hover:bg-surface-hover" onClick={() => show([h.i])}>
              <span className="truncate font-mono text-text">{h.shown}</span>
              <span className="ml-auto shrink-0 text-2xs text-text-tertiary">{h.kind}</span>
            </button>
          ))}
          {hits.length > 200 && <div className="px-2 py-1 text-2xs text-text-tertiary">… {hits.length - 200} more (Enter selects all)</div>}
        </div>
      )}
    </Modal>
  );
}

/** A pane's fixed y range; both fields empty: automatic again. */
function YRangeDialog({ pane, unit, log }: { pane: string; unit: string; log: boolean }) {
  const y = useS((s) => s.plot.y[pane]);
  const [lo, setLo] = useState(y?.lo == null ? "" : String(y.lo)), [hi, setHi] = useState(y?.hi == null ? "" : String(y.hi));
  const [a, b] = [spiceNum(lo.replace("°", "")), spiceNum(hi.replace("°", ""))], empty = !lo.trim() && !hi.trim(); // (spiceNum knows units of letters only)
  const bad = empty ? null : a == null || b == null || !Number.isFinite(a) || !Number.isFinite(b) ? "two numbers" : !(a < b) ? "the first the smaller" : log && a <= 0 ? "above 0 (a log axis)" : null;
  const submit = () => {
    if (bad) return;
    close();
    setYAxis(pane, { ...y, lo: empty ? undefined : a!, hi: empty ? undefined : b! });
  };
  return (
    <Modal title="Y Range" onSubmit={submit}>
      {/* (degrees: no SPICE reading to show; ° typed is fine) */}
      {((Num) => <>
        <Num label="From" value={lo} set={setLo} unit={unit} autofocus />
        <Num label="To" value={hi} set={setHi} unit={unit} hint="both empty: automatic" />
      </>)(unit === "°" ? TextField : NumField)}
      {bad && <p className="text-2xs text-status-warning">⚠ {bad}</p>}
    </Modal>
  );
}

/** Create subsystem: its name (a model of its own, written beside the diagram); a superstate's too. */
function SubsystemDialog({ insts, superstate = false }: { insts: string[]; superstate?: boolean }) {
  const [name, setName] = useState(superstate ? "Superstate" : "Subsystem"), [err, setErr] = useState(""), [busy, setBusy] = useState(false);
  const bad = /^[A-Za-z]\w*$/.test(name) ? null : "letters, digits and _, a letter first";
  const submit = () => {
    if (bad || busy) return;
    setBusy(true);
    createSubsystem(insts, name, superstate).then(close, (e) => (setErr(String(e)), setBusy(false)));
  };
  return (
    <Modal title={superstate ? "Create Superstate" : "Create Subsystem"} onSubmit={submit}>
      <p className="text-2xs text-text-secondary">{superstate
        ? `${insts.join(", ")}: a superstate of its own, ${name || "…"}.mo beside this diagram, a step of the sequence in their place. It is entered at their first step and left from their end step. A transition at its abortPort aborts it from any step.`
        : `${insts.join(", ")}: a model of its own, ${name || "…"}.mo beside this diagram, one part of it in their place. Connections that leave them get its connectors.`}</p>
      <TextField label="Name" value={name} set={setName} autofocus />
      {(bad || err) && <p className="text-2xs text-status-warning">⚠ {bad ?? err}</p>}
    </Modal>
  );
}

/** A new MCU block: its name (the first Pico, Pico2 … free in the folder offered), its files
 *  written beside the diagram (mcu_new), then placed. The diagram saved first: they need its folder. */
function NewMcuDialog() {
  const dir = useS((s) => dirOf(s.path)), classes = useMoClasses("");
  const [typed, setName] = useState<string | null>(null), [err, setErr] = useState(""), [busy, setBusy] = useState(false);
  const taken = new Set(classes.map((c) => c[0].toLowerCase()));
  const name = typed ?? ["Pico", ...Array.from({ length: 98 }, (_, i) => `Pico${i + 2}`)].find((n) => !taken.has(n.toLowerCase())) ?? "Pico";
  const bad = !dir ? "Save the diagram first: an MCU block is a file beside it" : /^[A-Za-z]\w*$/.test(name) ? null : "letters, digits and _, a letter first";
  const submit = () => {
    if (bad || busy) return;
    setBusy(true);
    invoke("mcu_new", { dir, class: name }).then(() => placeMo(name), (e) => (setErr(String(e)), setBusy(false)));
  };
  return (
    <Modal title="New MCU Block" onSubmit={submit}>
      <p className="text-2xs text-text-secondary">A Raspberry Pi Pico 2, emulated, running MicroPython: {name || "…"}.mcu.json beside this diagram, its program {(name || "…").toLowerCase()}/main.py. Its pins, program and firmware are then in Properties &gt; Microcontroller; every block of it runs what they say.</p>
      <TextField label="Name" value={name} set={setName} autofocus />
      {(bad || err) && <p className="text-2xs text-status-warning">⚠ {bad ?? err}</p>}
    </Modal>
  );
}

/** Export code: the cycle time it runs at (a PLC task's, a microcontroller's timer), then its folder. */
function ExportCodeDialog({ target }: { target: "c" | "st" | "plcopen" | "mpy" }) {
  const [cycle, setCycle] = useState(prefs.exportCycle.get);
  const [err, setErr] = useState(""), [busy, setBusy] = useState(false);
  // (a MicroPython module's Arm compiler, remembered: empty, one found on the PATH or the Pico extension's)
  const [cc, setCc] = useState(prefs.armCompiler.get);
  const ts = spiceNum(cycle), bad = ts == null || !(ts > 0) ? "a time above 0, in s" : null;
  const what = target === "c" ? "C (C99: a state struct, its startup and dostep; floats, no malloc)" : target === "st" ? "IEC 61131-3 Structured Text (a FUNCTION_BLOCK; LREAL)"
    : target === "mpy" ? "a native MicroPython module for a Raspberry Pi Pico 2 (the C, a wrapper and its test harness, the .mpy built where this computer has an Arm compiler)"
    : "PLCopen XML (the Structured Text's function block and functions for a PLC project's import, a program that calls the block as an example of its wiring, and notes on what stays to do by hand)";
  const submit = async () => {
    if (bad || busy) return;
    setBusy(true); // (from the folder's choice on: a second OK meanwhile does nothing)
    const path = useS.getState().path;
    const out = await open({ directory: true, defaultPath: (path && dirOf(path)) || undefined, title: "Export the code into" });
    if (typeof out !== "string") return setBusy(false);
    prefs.exportCycle.set(cycle);
    if (target === "mpy") prefs.armCompiler.set(cc.trim());
    exportCode(target, ts!, out, target === "mpy" ? cc.trim() : undefined).then(([files, note]) => {
      close();
      void message(`${files.map(fileName).join(", ")}: written into ${out}.${note ? `\n\n${note}` : ""}`, { title: "Code exported" });
    }, (e) => (setErr(String(e)), setBusy(false)));
  };
  return (
    <Modal title={target === "c" ? "Export Code as C" : target === "st" ? "Export Code as Structured Text" : target === "mpy" ? "Export Code as MicroPython Module" : "Export Code as PLCopen XML"} onSubmit={submit}>
      <p className="text-2xs text-text-secondary">The diagram as {what}, run once a cycle: its connectors the code's inputs and outputs; Fabelica's control and logic blocks as their sampled twins, whatever else continuous discretized (a state an Euler step a cycle, events and time seen once a cycle); its open inputs as their properties give them. Fluid and heat parts are not exported. Files of the same name in the folder are replaced (an earlier export of it).</p>
      <p className="text-2xs text-text-secondary">The code comes without warranty: it is not verified or certified, and not made for safety functions. Review and test it before it controls anything.</p>
      <NumField label="Cycle time" value={cycle} set={setCycle} unit="s" autofocus />
      {target === "mpy" && <TextField label="Arm compiler" value={cc} set={setCc} placeholder="found by itself"
        hint="arm-none-eabi-gcc, or its folder: it builds the .mpy. Empty: one on the PATH or the Raspberry Pi Pico extension's (~/.pico-sdk). Without one, the sources and a make file." />}
      {(bad || err) && <p className="whitespace-pre-wrap text-2xs text-status-warning">⚠ {bad ?? err}</p>}
    </Modal>
  );
}

/** Export MTP: where the POL finds the PEA (its OPC UA server, namespace, each attribute's node), then its
 *  folder. At first as the project's coupling has it: fabelica's own server, or the PLC it is a client of. */
function ExportMtpDialog() {
  const c = useS((s) => s.coupling);
  // (fabelica's own server where it serves, else the PLC it is a client of)
  const plc = c.client && !c.server;
  const [endpoint, setEndpoint] = useState(() => (plc ? c.url : `opc.tcp://localhost:${c.port}`));
  const [namespace, setNamespace] = useState("urn:fabelica:signals");
  const [ids, setIds] = useState("{instance}.{attribute}");
  const [err, setErr] = useState(""), [busy, setBusy] = useState(false);
  const bad = !/^opc\.tcp:\/\/\S+$/.test(endpoint.trim()) ? "an endpoint opc.tcp://host:port" : !ids.includes("{instance}") || !ids.includes("{attribute}") ? "node ids with {instance} and {attribute}" : null;
  const submit = async () => {
    if (bad || busy) return;
    setBusy(true);
    const path = useS.getState().path;
    const out = await open({ directory: true, defaultPath: (path && dirOf(path)) || undefined, title: "Export the MTP into" });
    if (typeof out !== "string") return setBusy(false);
    exportMtp(endpoint.trim(), namespace.trim(), ids.trim(), out).then(([files, note]) => {
      close();
      void message(`${files.map(fileName).join(", ")}: written into ${out}.${note ? `\n\n${note}` : ""}`, { title: "MTP exported" });
    }, (e) => (setErr(String(e)), setBusy(false)));
  };
  return (
    <Modal title="Export MTP" onSubmit={submit}>
      <p className="text-2xs text-text-secondary">The diagram as a process equipment assembly after VDI/VDE/NAMUR 2658: its services, procedures, parameters and values (the blocks of Fabelica.Automation.MTP), each attribute a node of the OPC UA server below, for a process orchestration layer (POL) to import. Written as &lt;Model&gt;.mtp, and as &lt;Model&gt;.aml beside it (for a POL that reads the AML alone), with the NodeSets of its type plate for a PLC's information model (VDI/VDE/NAMUR 2658-5.1). Their ids stay the same from export to export.</p>
      <TextField label="Endpoint" value={endpoint} set={setEndpoint} autofocus compact />
      <TextField label="Namespace" value={namespace} set={setNamespace} compact />
      <TextField label="Node ids" value={ids} set={setIds} compact />
      <p className="text-2xs text-text-secondary">fabelica's own server: {"{instance}.{attribute}"} in urn:fabelica:signals. A PLC's: as its OPC UA server names the variables, e.g. {"|var|PLC.Application.GVL_MTP.{instance}.{attribute}"}.</p>
      {(bad || err) && <p className="whitespace-pre-wrap text-2xs text-status-warning">⚠ {bad ?? err}</p>}
    </Modal>
  );
}

/** The x axis from … to (the zoom, by number). */
function XRangeDialog({ unit, log }: { unit: string; log: boolean }) {
  const z = useS((s) => s.plot.zoom);
  const [lo, setLo] = useState(z ? String(z[0]) : ""), [hi, setHi] = useState(z ? String(z[1]) : "");
  const [a, b] = [spiceNum(lo), spiceNum(hi)], empty = !lo.trim() && !hi.trim();
  const bad = empty ? null : a == null || b == null || !Number.isFinite(a) || !Number.isFinite(b) ? "two numbers" : !(a < b) ? "the first the smaller" : log && a <= 0 ? "above 0 (a log axis)" : null;
  const submit = () => {
    if (bad) return;
    close();
    setPlot({ zoom: empty ? null : [a!, b!] });
    window.dispatchEvent(new Event("nomospice:x-range")); // (the plot applies it)
  };
  return (
    <Modal title="X Range" onSubmit={submit}>
      <NumField label="From" value={lo} set={setLo} unit={unit} autofocus />
      <NumField label="To" value={hi} set={setHi} unit={unit} hint="both empty: all of it" />
      {bad && <p className="text-2xs text-status-warning">⚠ {bad}</p>}
    </Modal>
  );
}

/** How the spectrum is computed: the window, dB or the amplitude itself, the number of points. */
function FftDialog() {
  const o = useS((s) => s.plot.fftOpts) ?? FFT_DEFAULT;
  const [win, setWin] = useState<string>(o.window), [lin, setLin] = useState(o.lin ? "lin" : "db"), [n, setN] = useState(String(o.n));
  const submit = () => {
    close();
    setPlot({ fftOpts: { window: win as FftWindow, lin: lin === "lin", n: +n } });
  };
  return (
    <Modal title="FFT Settings" onSubmit={submit}>
      <Select label="Window" value={win} set={setWin} options={Object.entries(FFT_WINDOWS).map(([k, w]) => [k, w.label])}
        hint="Hann: the usual; Blackman-Harris: small lines beside big ones; flat top: amplitudes exact; rectangular: only for a whole number of periods" />
      <Select label="Amplitude" value={lin} set={setLin} options={[["db", "dB (1 V: 0 dB)"], ["lin", "linear (V, A …)"]]} />
      <Select label="Points" value={n} set={setN} options={[["0", "automatic (from the time steps)"], ...[12, 14, 16, 18, 20].map((k): [string, string] => [String(2 ** k), (2 ** k).toLocaleString("en")])]}
        hint="more points than the run computed only interpolate between them" />
    </Modal>
  );
}

/** The quick reference (?): what the keys, clicks and menus do, by task. ⌘ is Ctrl off a Mac. */
/** The quick reference: sections, each with its rows and the kind of document it is for. */
const HELP: [string, [string, string][], "diagram" | "schematic" | "both"][] = [
  ["Drawing", [
    ["R C L D V I", "place a resistor, capacitor, inductor, diode, voltage or current source"],
    ["P, F2, ⌘K", "any part: the component library (symbols, models, subcircuits)"],
    ["G · W · N", "ground · wire (click, click; Esc ends) · net label"],
    ["S · T", "SPICE directive (.tran, .param, .step …) · comment"],
    ["⌃R · ⌃E", "rotate · mirror (the part being placed, or the selection)"],
    ["drag · M or F7", "move parts, their wires following · move them off their wires"],
    ["⌘C ⌘X ⌘V · ⌘D", "copy, cut, paste (also between windows) · duplicate"],
    ["⌘Z · ⇧⌘Z · ⌘A", "undo · redo · select all"],
    ["Del, ⌫ · F5", "delete the selection · the delete tool (click what goes)"],
    ["⌘F · Space", "find parts, labels, texts · fit the view"],
    ["double-click · right-click", "edit a part (value, model, its L/W/area) · its menu"],
  ], "schematic"],
  ["Simulating", [
    ["⌘↵", "run (the toolbar's lightning: Live, a run after every edit)"],
    ["the toolbar's sliders", "Edit simulation command: the analysis in a form (.tran, .ac, .dc, .op, .noise, .tf, .pz, .sens), each its own result tab"],
    ["⌘L", "the log and the netlist"],
    [".step param R list 1k 2k", "a family of curves, .meas per step; {mc(1k,0.05)} with .step param run 1 100 1: Monte Carlo"],
    ["E1 … Laplace=1/(1+s*tau)", "a transfer function as a source"],
    ["⌘O a .cir, .net, .sp", "a netlist, run as it is (its first save asks where: an .asc, never over it)"],
  ], "schematic"],
  ["Plotting", [
    ["click a wire · a part", "its voltage · its current (near a pin: that pin's, Ib(Q1))"],
    ["drag from wire to wire", "the voltage between them, V(a,b)"],
    ["a trace's menu", "a pane of its own; the plot's: FFT settings, x axis log/linear and range, hide the phase, mark data points"],
    ["after .op", "hover a wire or part: its voltage or current; canvas menu: Show operating point"],
    ["Add trace", "an expression: V(out)-V(in), I(R1), P(R1)+P(R2) (a part's power, W), db(), group_delay() …"],
    ["click · shift-click", "cursor A · cursor B; shift-drag: the range A–B (average, RMS, integral)"],
    ["drag · wheel · dbl-click", "zoom · zoom and pan · reset"],
    ["right-click a trace's row", "(in the table beside the plot) right axis, another unit's pane, group delay, remove"],
    ["right-click the plot", "FFT, Nyquist, Nichols, log or fixed y axis, CSV, SVG, .raw"],
  ], "schematic"],
  ["Files", [
    ["⌘S · ⌘O", "save · open (.asc, netlists): here while this window is empty, else in a window of its own"],
    ["⌘N · ⌘W", "new window · close it (the last one: emptied)"],
    ["the menu bar", "every command, with its key"],
    ["⌘,", "the libraries: a schematic's model libraries (Micro-Cap 12, your folders); a diagram's Modelica libraries (folders, libraries from GitHub, their versions)"],
    ["drop a .lib/.sub on it", "an .include directive for it"],
    ["right-click the canvas", "export the schematic as SVG"],
  ], "both"],
  ["Modelica text (the Text view)", [
    ["F8 · ⇧F8", "to the next problem, the one before (the model is checked by itself after each edit; Check: now)"],
    ["typing · ⌃Space", "complete: keywords, the libraries' classes, a component's members (tank.)"],
    ["hover · F12, ⌘-click a name · ⇧F12", "what it is (its class, the description) · to its declaration (a class opened) · every use selected"],
    ["⌘F · ⌥⌘G", "find and replace · go to a line"],
    ["⌘/ · ⇧⌥F", "comment out · format the text (rumoca's formatter)"],
    ["⌥⌘[ · ⌥⌘] · ⇧⌘M", "fold · unfold (the toolbar: every annotation) · the problems as a list"],
    ["⌘D · ⌥-drag", "the next occurrence too · a rectangle: cursors on several lines"],
  ], "diagram"],
  ["Process diagrams (the Fabelica library)", [
    ["Fabelica", "the bundled library: process parts on Modelica.Fluid (Process: tanks, valves, pumps, pipes, drum, heat exchanger), heat (Thermal), drives, controllers, interlocks, transmitters (Automation); they connect to the MSL's"],
    ["Fabelica", "its parameters and signals in plant units (bar, °C, %, m³/h, mm, kW); its drives (ValveDrive, ValveDriveOpenClose, ValveDrivePulse, ValvePositioner; PumpDrive, PumpDrivePulse) take the PLC's commands, their Y to a valve's Position, a pump's Speed"],
    ["Controllers", "Fabelica.Automation.Control, beside the drives (Automation.Drives): PIDController (output in %, manual, hold, feedforward; DirectActing: the output rises with PV), TwoPointController, SplitRange, Selector, RatioStation, LeadLag, DeadTime, SetpointRamp, LookupTable1D and 2D"],
    ["Instrumentation", "Fabelica.Automation.Instrumentation: SensorLag (first or second order: a thermowell), Transmitter (4–20 mA, NE 43: WireBreak, ShortCircuit, Fault; Y held or at an end), Noise (Sigma, Tc, Seed), Quantizer (an analog input's bits); a Fault on a PIDController's Hold keeps its output"],
    ["Heat", "Fabelica.Thermal: HeatLoss (UA in W/K, TAmbient: a signal or its open value), WallCapacity (a vessel's wall: Mass, cp, UA_inner; TemperatureStart as the tank's), Radiator (EN 442 on its water in Cells cells: Qn at 75/65/20 °C, n), Room (C, UA; T and M), CombustionChamber (a gas line, a Burner's Q); heat as Q in kW, Q_In passes a heater's on"],
    ["Fittings", "Fabelica.Process.Valves: CheckValve (OpeningPressure, OpeningBand; IsOpen, m_flow; behind a pump it holds a head below its OpeningPressure), PressureReducer (SetPressure absolute, ProportionalBand, Kvs; PressureOut); Fabelica.Process.Fittings.Filter (Kvs, CloggingRate per m³, Clean; dP to a LimitSwitch)"],
    ["Machine sets", "Fabelica.Process.Pumps.Shaft: a turbine's P to Drive, a compressor's P to Driven, a generator's Load; its Speed in % (Inertia, NominalSpeed) to the compressor's Speed. A compressor's P is the power it takes"],
    ["Long lines", "Fabelica.Process.Fittings.LongPipe: a liquid line that holds its contents (Length, Diameter in mm, Cells): what enters arrives TransportTime s later (at the present flow, at most TransportTimeMax), UAPerMetre in W/(m·K) lost to TAmbient (Loss in kW), T the outlet's, TP along it"],
    ["Interlocks", "Fabelica.Automation.Logic: LimitSwitch (with hysteresis), Latch (ResetPriority), OnDelay and OffDelay, Voter2oo3, EdgeDetector (pulses for pulse drives), StepChain (Start, Transition[i], Reset; Step, Active[i], Done); a trip is fail-safe: a permissive latch, the trip on its Reset"],
    ["NetMedium", "Fabelica.Process.Net.NetMedium in a fluid net: its medium (in its properties) goes into every part of that net"],
    ["system", "a diagram with fluid parts has inner Modelica.Fluid.System system: ambient pressure and temperature, gravity"],
    ["tank", "spills over its height; its outlet closes as it runs dry"],
    ["water and steam", "a net set to IF97 boils (a drum's steam): it runs slower than constant-property water"],
    ["Simulate", "the model tree: each part's parameters and, after a run, its variables; tick one to plot it"],
    ["Real time", "signal connectors nothing connects or sets are left out; a part's value forced by its hand: what reads it sees that"],
    ["Open inputs", "a component's input not connected: its value in its properties (a preset, 0.5), none given: 0 or false; no source needed to run, by hand in Real time (its faceplate)"],
    ["Main domain", "the physical domain most of a sheet's connections are of (mostly Fluid) is drawn black or white, as the theme; signals keep their colors"],
    ["Resize", "Design: a selected component's corners: drag them, it grows or shrinks about its centre (tenths); its connections follow, its connectors keep their size"],
    ["Mixtures", "Fabelica.Media.LiquidMixture: a liquid of A, B, C, D and I; a PressureBoundary feeds its X, a tank starts with its XStart; set it by a NetMedium in the net"],
    ["Reactor", "Fabelica.Process.Reactors.StirredTankReactor: Reaction A + B > C … A + 2B > C + 2D, first order in each, its catalyst's activity, ReactionEnthalpy as its heat; its liquid a LiquidMixture"],
    ["Column", "Fabelica.Process.Separators.Column: a shortcut model for all five components: A the light key, B the heavy key, C, D and I by their boiling points (BoilingPointsOther); reflux vessel and sump as tanks, the keys' separation after the operating point (DesignDistillateFraction, DesignBottomsFraction), sharper with more reflux; boil-up from the reboiler's duty; what its condenser cannot condense (boiling below the cooling water + MinTemperatureDifference, or beyond its area) leaves at I, or stays in the reflux vessel when I takes nothing"],
    ["Checks", "before a run fabelica checks a Modelica diagram itself: one medium per fluid net, a mixture where a part needs one; a part with a problem is marked red (its message on hover), a run stops with it; a failed run's errors mark the parts they name"],
    ["Component Library", "P (or F2, ⌘K): the classes as a tree of packages, those placed last first; typed words find a class by its name, its package or its description (cv: ControlValve), Enter places the best; the class chosen is drawn with its connectors and parameters, and what it does: a short experiment's curves (a valve's characteristics, a pump's curve, a block's step response), computed once and kept"],
    ["Linear analysis", "right-click a signal's connection for an analysis point (u an input perturbation, y an output measurement, L the loop opened there: its gain and phase margins and the sensitivity peak Ms); in the Linear analysis panel add an open input or any variable; linearize at the run's state now (drive the plant there in Real time), a snapshot, its start, or the steady state; Bode, step, Nyquist, poles and zeros, the modes (which states carry each), the matrices A, B, C, D to copy for MATLAB, Python or Modelica; exact derivatives (rumoca's automatic differentiation), several operating points overlaid"],
    ["Connector names", "in the design every part's connectors are named, small, beside each (above where a connection leaves it): where to connect what; not in Real time nor in an export"],
    ["Quick search", "double-click an empty spot of the diagram (or schematic): type a few letters, Enter places the part there; Esc closes it"],
    ["Library panel", "click a class to place it (it follows the mouse), or drag it onto the diagram: it lands where it is dropped"],
    ["Tank position", "a tank's Position: Vertically (standing) or Horizontally (lying, a horizontal cylinder: its level from its volume); Closed: a gas cushion above the liquid, its pressure p_gas rising as it fills (PressureStart at the start). Its symbol follows, in the design too"],
    ["Units", "an indicator's Unit: the unit of its PV and its switching values (bar, mbar, Pa, psi …; °C, °F, K; m, mm, ft, in, %; kg/s … m³/h …)"],
    ["Valve polygon", "a valve's Characteristic Polygon: its Kv in % of Kvs over the position by CharacteristicPoints's points, e.g. [0, 0; 50, 10; 100, 100]"],
    ["Pump drives", "PumpDrive, PumpDrivePulse: Dir backwards (switched only while it stands), Speed 0 its low speed LowSpeed; feedbacks IsRunning, AtFullSpeed, IsReverse"],
    ["Tank ports", "a tank's NumberOfPorts and PortHeights (m over its bottom, one each) in its properties: its ports on its wall at their heights; above the level a port only takes in. Fewer ports: the connections of those gone go"],
    ["Live symbols", "Real time: the symbols show their state, as the icons' DynamicSelect says: a valve's opening, a pump running (a light grey, and Run as a word: ISA-101), a tank's level as a fill and in %, a transmitter's value; the circles of the fluid, heat and measuring ports left out, a signal's arrow stays"],
    ["⧉ plot window", "Real time: the plot in a window of its own, the diagram gets the room; closed, it is back"],
  ], "diagram"],
  ["Hierarchy", [
    ["a label's Port", "in, out, bidirectional: a pin of this schematic's block"],
    ["right-click the canvas", "Create block symbol: name.asy beside it, ports as pins; place it in a schematic of that folder"],
    ["right-click a block", "Open its schematic; the status bar's ↑ leads back up"],
    ["a block's Value", "parameters for its schematic: R=10k (its .param R=1k the default)"],
    ["⌘O an .asy · right-click a part", "edit a symbol: W lines, N pins, the canvas menu's Symbol attributes · Edit its symbol"],
  ], "schematic"],
];

function HelpDialog() {
  // (the open document's kind first, the other's after a heading of its own)
  const kind = isModelicaDoc(useS.getState().path) ? "diagram" : "schematic";
  const mine = HELP.filter((h) => h[2] !== (kind === "diagram" ? "schematic" : "diagram"));
  const other = HELP.filter((h) => h[2] === (kind === "diagram" ? "schematic" : "diagram"));
  const sections = (list: typeof HELP) => list.map(([section, rows]) => (
          <section key={section}>
            <h3 className="mb-1 font-medium text-text-strong">{section}</h3>
            <table className="w-full table-fixed">
              <tbody>
                {rows.map(([keys, what]) => (
                  <tr key={keys} className="border-b border-border-subtle align-top">
                    <td className="w-[38%] py-1 pr-2 font-mono text-2xs text-text-strong">{shortcut(keys)}</td>
                    <td className="py-1 text-text-secondary">{what}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        ));
  return (
    <Modal title="Quick reference" wide="xl" ok="Close" cancel={false} onSubmit={close}>
      <div className="grid max-h-[70vh] grid-cols-2 gap-x-6 gap-y-3 overflow-auto pr-1 text-xs">
        {sections(mine)}
        <h3 className="col-span-2 mt-2 border-t border-border pt-2 text-2xs font-medium tracking-wide text-text-tertiary uppercase">{kind === "diagram" ? "For SPICE schematics" : "For Modelica diagrams"}</h3>
        {sections(other)}
        <p className="col-span-2 text-2xs text-text-tertiary">
          Tutorials, how-to guides and the reference are in the{" "}
          <button type="button" className="underline hover:text-text-strong" onClick={() => void invoke("open_manual").catch((e) => message(String(e), { kind: "error" }))}>fabelica manual</button> (F1, the book in the toolbar, the Help menu).
        </p>
      </div>
    </Modal>
  );
}

/** Version, license, and every third-party component with its license (same list as NOTICE.md). */
function AboutDialog() {
  const [version, setVersion] = useState("");
  const [texts, setTexts] = useState<string | null>(null);
  useEffect(() => void getVersion().then(setVersion, () => {}), []);
  const table = (list: typeof thirdParty.included) => (
    <table className="w-full table-fixed text-xs">
      <thead className="text-left text-text-tertiary">
        <tr className="border-b border-border"><th className="w-[38%] py-1 font-normal">Component</th><th className="font-normal">Used for</th><th className="w-[30%] font-normal">License</th></tr>
      </thead>
      <tbody>
        {list.map((c) => (
          <tr key={c.name} className="border-b border-border-subtle align-top">
            <td className="py-1 pr-2 text-text-strong">{c.name}{c.url && <div className="select-text truncate font-mono text-2xs text-text-tertiary">{c.url}</div>}</td>
            <td className="py-1 pr-2 text-text-secondary">{c.use}</td>
            <td className="py-1 font-mono text-2xs">{c.license}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
  return (
    <Modal title="About fabelica" wide="xl" ok="Close" cancel={false} onSubmit={close}>
      <div className="flex max-h-[70vh] flex-col gap-3 overflow-auto pr-1 text-xs">
        <p className="leading-5 text-text-secondary">
          <span className="font-medium text-text-strong">fabelica {version}</span> is free software under the GNU Affero General
          Public License v3.0 or later, and comes without warranty of any kind (the license's sections 15 and 16): what a
          simulation shows and what the code export writes is yours to check before anything depends on it. The code it exports is free of the license's conditions (the
          code export exception, among the license texts). Source code: <span className="select-text font-mono">https://github.com/Fab21-Hochschule-Dusseldorf/fabelica</span>
        </p>
        <Button type="button" className="self-start" onClick={() => void checkForUpdate(true)}>Check for updates</Button>
        <h3 className="font-medium text-text-strong">Built with</h3>
        {table(thirdParty.included)}
        <h3 className="font-medium text-text-strong">Used, but not included</h3>
        {table(thirdParty.external)}
        <p className="leading-5 text-text-tertiary">{thirdParty.notice}</p>
        {texts == null ? (
          <Button type="button" className="self-start" onClick={() => Promise.all([import("../LICENSE?raw"), import("../THIRD-PARTY-LICENSES.txt?raw"), import("../EXPORT-EXCEPTION.md?raw")]).then(([own, third, exported]) => setTexts(`${exported.default}\n\n${"=".repeat(80)}\n\n${third.default}\n\n${"=".repeat(80)}\nfabelica - GNU Affero General Public License v3.0\n${"=".repeat(80)}\n\n${own.default}`))}>
            Show full license texts
          </Button>
        ) : (
          <pre className="max-h-[40vh] select-text overflow-auto rounded-control border border-border bg-surface-panel p-2 font-mono text-2xs leading-4 text-text-secondary">{texts}</pre>
        )}
      </div>
    </Modal>
  );
}


export const Dialogs = memo(function Dialogs() {
  const dialog = useS((s) => s.dialog);
  const items = useS((s) => s.items);
  if (!dialog) return null;
  const commitAt = (index: number) => (next: Item) => {
    if (JSON.stringify(next) !== JSON.stringify(items[index])) commit(items.map((x, i) => (i === index ? next : x)));
    close();
  };
  /** A directive: the simulation form if it holds an analysis the form writes back unchanged, else the directive forms. */
  const directive = (index: number, raw?: boolean, draft?: string) => {
    const it = items[index] as Extract<Item, { t: "text" }>;
    const line = analysisLine(it.text);
    if (!raw && line && analysisEditable(it.text)) return <SimDialog key={index} index={index} />;
    return <DirectiveDialog key={`${index}${raw || line ? "raw" : ""}`} item={draft === undefined ? it : { ...it, text: draft }} title="SPICE Directive" raw={raw || !!line} onDone={commitAt(index)} />;
  };
  const settings = (page?: SettingsPage) => <SettingsDialog page={page} render={(p) => (p === "coupling" ? <CouplingDialog /> : p === "spice-libraries" ? <PartsDialog libraries /> : null)} />;
  switch (dialog.k) {
    case "edit": {
      const it = items[dialog.index];
      if (!it || it.t === "draw") return queueMicrotask(close), null; // (gone, or a drawing: nothing to edit; not left open, holding the hotkeys)
      // an alternative analysis (a comment of nothing but analyses: the tabs offer it) opens the form
      const lines = it.t === "text" ? it.text.split("\n") : [];
      if (it.t === "text" && !it.directive && !dialog.raw && !isSymbolDoc(useS.getState().path) && analysisOptions([it]).length && analysisEditableAt(lines, analysisLineIndex(lines, null, false))) return <SimDialog key={dialog.index} index={dialog.index} />;
      if (it.t === "text") return it.directive ? directive(dialog.index, dialog.raw, dialog.draft) : <DirectiveDialog key={dialog.index} item={dialog.draft === undefined ? it : { ...it, text: dialog.draft }} title="Comment" raw onDone={commitAt(dialog.index)} />;
      // (a new name: the connections naming the part are renamed with it)
      if (it.t === "sym" && isModelicaDoc(useS.getState().path)) return <MoEditDialog key={dialog.index} item={it} />;
      if (it.t === "conn") return queueMicrotask(close), null; // (a connection: nothing to edit)
      return <ItemForm key={dialog.index} item={it} title={it.t === "sym" ? `Edit ${it.attrs.InstName ?? it.sym}` : isSymbolDoc(useS.getState().path) ? "Pin" : "Net Name"} onDone={commitAt(dialog.index)} />;
    }
    case "new": {
      const at = dialog.at;
      const place = (it: Item) => (at && it.t !== "wire" && it.t !== "raw" && it.t !== "draw" && it.t !== "conn" /* (for the type: only texts and labels come here) */ ? (commit([...items, { ...it, x: at[0], y: at[1] }]), close()) : useS.setState({ dialog: null, tool: { k: "place", item: it } }));
      if (dialog.item.t === "text") return <DirectiveDialog item={dialog.item} title={dialog.item.directive ? "SPICE Directive" : "Comment"} raw={!dialog.item.directive} onDone={place} />;
      return <ItemForm item={dialog.item} title={isSymbolDoc(useS.getState().path) ? "Pin" : "Net Name"} onDone={place} />;
    }
    case "sim": { // the form also for an analysis it does not fully cover: it says so, and OK rewrites the line
      if (dialog.add) return <SimDialog kind0={dialog.add} />;
      const tab = currentTab(useS.getState()), i = analysisItem(items, tab); // what the shown result tab runs
      return <SimDialog key={i} index={i >= 0 ? i : undefined} of={tab} />;
    }
    case "parts": if (isModelicaDoc(useS.getState().path)) return <MoCatalog />;
      if (dialog.libraries) return settings("spice-libraries");
      return <PartsDialog replace={dialog.replace} kind0={dialog.kind} libraries={dialog.libraries} />;
    case "trace": return <TraceDialog />;
    case "find": return <FindDialog />;
    case "yrange": return <YRangeDialog pane={dialog.pane} unit={dialog.unit} log={dialog.log} />;
    case "xrange": return <XRangeDialog unit={dialog.unit} log={dialog.log} />;
    case "fft": return <FftDialog />;
    case "about": return <AboutDialog />;
    case "help": return <HelpDialog />;
    case "palette": return <Palette />;
    case "symattrs": return <SymbolAttrs />;
    // (each setting a page of the one Settings window, whoever asks for it)
    case "settings": return settings(dialog.page);
    case "export": return <ExportDialog target={dialog.target} />;
    case "coupling": return settings("coupling");
    case "mo-libraries": return settings("mo-libraries");
    case "c-compiler": return settings("c-compiler");
    case "language-model": return settings("language-model");
    case "subsystem": return <SubsystemDialog insts={dialog.insts} superstate={dialog.superstate} />;
    case "new-mcu": return <NewMcuDialog />;
    case "export-code": return <ExportCodeDialog target={dialog.target} />;
    case "export-mtp": return <ExportMtpDialog />;
  }
});
