// A part's parameters to estimate from measured data (the Identification tab): its annotation's
// `__fabelica(estimate(Kvs(min = 5, max = 40), T(min = 0, max = 120)))`, kept as the item's
// attrs.Estimate (the text inside `estimate(…)`). Its modifier stays its value, the start of a fit.
import type { Item } from "./types";

/** A parameter's bounds for its estimate. */
export type Mark = { min: number; max: number };

const num = (v: number) => (Number.isInteger(v) ? String(v) : String(Number(v.toPrecision(6))));

/** A field's text as a number (none, blank, an expression: NaN; `Number("")` would be 0). */
export const toNumber = (text: string | undefined) => (text != null && text.trim() !== "" ? Number(text) : NaN);

/** The marks an `estimate(…)` holds, by parameter (a bound no number, `2*3`: NaN, said at the fit). */
export function parseEstimate(text: string | undefined): Map<string, Mark> {
  const out = new Map<string, Mark>();
  for (const e of entries(text ?? "")) {
    const m = /^([A-Za-z_]\w*)\s*(?:\(([\s\S]*)\))?$/.exec(e);
    if (!m) continue;
    const arg = (k: string) => toNumber(new RegExp(`\\b${k}\\s*=\\s*([^,]*)`).exec(m[2] ?? "")?.[1]);
    out.set(m[1], { min: arg("min"), max: arg("max") });
  }
  return out;
}

/** Marks as `estimate(…)` holds them. */
export const formatEstimate = (marks: Map<string, Mark>) =>
  [...marks].map(([n, b]) => `${n}(${[["min", b.min], ["max", b.max]].filter(([, v]) => Number.isFinite(v)).map(([k, v]) => `${k} = ${num(v as number)}`).join(", ")})`).join(", ");

/** Whether a parameter is a dead time (searched over its bounds before it is fitted). */
export const isDelay = (sym: string, param: string) => (/DeadTime$/.test(sym) && param === "T") || param === "delayTime";

/** Bounds to start with for a parameter of value `v`: a factor of four either way (a dead time:
 *  from 0 up). */
export function defaultBounds(v: number, delay: boolean): Mark {
  if (delay) return { min: 0, max: Math.max(4 * v, 10) };
  if (v > 0) return { min: v / 4, max: v * 4 };
  if (v < 0) return { min: v * 4, max: v / 4 };
  return { min: -1, max: 1 };
}

/** An `estimate(…)`'s entries as written: split at its commas outside brackets. */
function entries(text: string) {
  const out: string[] = [];
  let depth = 0, from = 0;
  for (let i = 0; i <= text.length; i++) {
    const c = text[i];
    if (c === "(") depth++;
    else if (c === ")") depth--;
    else if ((c === "," && depth === 0) || i === text.length) (out.push(text.slice(from, i).trim()), (from = i + 1));
  }
  return out.filter(Boolean);
}

/** The items with item `idx`'s mark of `param` set (none: taken away); its other marks as written. */
export function setMark(items: Item[], idx: number, param: string, mark: Mark | null): Item[] {
  return items.map((it, i) => {
    if (i !== idx || it.t !== "sym") return it;
    const rest = entries(it.attrs.Estimate ?? "").filter((e) => /^[A-Za-z_]\w*/.exec(e)?.[0] !== param);
    const all = mark ? [...rest, formatEstimate(new Map([[param, mark]]))] : rest;
    const attrs = { ...it.attrs };
    if (all.length) attrs.Estimate = all.join(", ");
    else delete attrs.Estimate;
    return { ...it, attrs };
  });
}
