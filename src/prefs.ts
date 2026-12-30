// What fabelica keeps on this computer (localStorage), in one place: each key, typed, with its default.
// No storage (a private window): nothing kept, each read its default.
import type { ThemePreference } from "./lib/theme";
import type { LibEntry } from "./types";

/** Keys of nomospice's days, by their names now: each value read once into its new name where that has
 *  none, then `fabelica.renamed` set (a value reset later is not brought back from the old name). The
 *  old keys stay, for an older version of the app. */
const RENAMED = [["nomospice.panelShare", "fabelica.panelShare"], ["nomospice.recentParts", "fabelica.recentParts"]] as const;
let renamed = false;
function storage() {
  if (!renamed) {
    renamed = true;
    if (localStorage.getItem("fabelica.renamed") == null) {
      for (const [old, now] of RENAMED) {
        const v = localStorage.getItem(old);
        if (v != null && localStorage.getItem(now) == null) localStorage.setItem(now, v);
      }
      localStorage.setItem("fabelica.renamed", "1");
    }
  }
  return localStorage;
}
const read = (key: string) => {
  try {
    return storage().getItem(key);
  } catch {
    return null;
  }
};
const write = (key: string, value: string | null) => {
  try {
    if (value == null) storage().removeItem(key);
    else storage().setItem(key, value);
  } catch { /* (no storage: not kept) */ }
};
/** JSON as stored; undefined where it is none */
const json = (s: string): unknown => {
  try {
    return JSON.parse(s);
  } catch {
    return undefined;
  }
};

/** The value kept under `key`: `get` decodes what is stored (null: nothing), `set` keeps one, `clear`
 *  drops it (the default then). */
function pref<G, S = G>(key: string, decode: (s: string | null) => G, encode: (v: S) => string) {
  return { key, get: () => decode(read(key)), set: (v: S) => write(key, encode(v)), clear: () => write(key, null) };
}
const text = (key: string, fallback: string) => pref(key, (s) => s ?? fallback, (v: string) => v);
/** a number (0 where none is kept, NaN where it is none) */
const number = (key: string) => pref(key, (s) => Number(s), (v: number) => String(v));
const list = <T>(key: string, keep: (x: unknown) => x is T) => pref(key, (s): T[] => ((v) => (Array.isArray(v) ? v.filter(keep) : []))(json(s ?? "[]")), (v: T[]) => JSON.stringify(v));

export const prefs = {
  /** light, dark or the system's (lib/theme.ts); another window's change comes as a storage event of this key */
  theme: pref("theme", (s): ThemePreference | null => (s === "system" || s === "light" || s === "dark" ? s : null), (v: ThemePreference) => v),
  /** the bottom panel's share of the window's height */
  panelShare: number("fabelica.panelShare"),
  /** the width of the readout beside the plot, in px */
  readoutWidth: number("fabelica.readoutWidth"),
  /** the Text view's annotations folded (the default) or shown */
  annotationsFolded: pref("fabelica.editor.annotations", (s) => s !== "shown", (v: boolean) => (v ? "folded" : "shown")),
  /** the parts placed last (the component dialog's first group) */
  recentParts: list("fabelica.recentParts", (_x): _x is LibEntry => true),
  /** the Modelica classes placed last, newest first */
  recentMo: list("fabelica.recentMo", (x): x is string => typeof x === "string"),
  /** the coupling last used, for a diagram in no project folder (its passwords never: store/coupling.ts);
   *  as written, undefined where it cannot be read */
  coupling: pref("fabelica.coupling", (s) => json(s ?? "{}"), (v: object) => JSON.stringify(v)),
  /** Export code's cycle time, as typed */
  exportCycle: text("fabelica:export-cycle", "0.1"),
  /** a MicroPython module's Arm compiler (empty: one found) */
  armCompiler: text("fabelica:arm-compiler", ""),
  /** the APC panel's server */
  apcUrl: text("fabelica:apc-url", ""),
  /** what the phases of diagram `path`'s start took the last time, in ms (store/mo.ts) */
  startTimes: (path: string | null) =>
    pref(`fabelica.start:${path ?? ""}`, (s) => ((t) => (t && typeof t === "object" ? (t as Record<string, number>) : null))(json(s ?? "null")), (v: Record<string, number>) => JSON.stringify(v)),
};
