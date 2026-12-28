import { createContext, memo, useCallback, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { useShallow } from "zustand/react/shallow";
import { Maximize, Minus, Plus } from "lucide-react";
import type { Item, MoShape, Shape, SymbolDef } from "./types";
import { dynamicRefs, dynamicShapes, evalMo, hasVisibility, paramsOf, parseMo } from "./moexpr";
import { screenShape } from "./screens";
import { invoke } from "@tauri-apps/api/core";
import { message } from "@tauri-apps/plugin-dialog";
import {
  autoPlace, autoRoute, box, connectivity, connPins, connShape, defOf, instPins, moveSegment, pairs, pinNear, squareLine, scaleOf, pinLine, portOf, arcSpan, dragPlan, mirror, modelSub, outline, pins, prefixOf, rotate, dropZeroWires, dropZeroWiresKeepSel, GRID, hit, isNet, isShape, partCurrent, labelRect, leftLabels, matrix, shifted, snap, symBox,
  modifiers, signalOf, textLines, union, xform, type Box, type Lib, type Pt,
  unwiredPins, symKey, pinsOn,
} from "./geom";
import { canProbe, commit, NEW_MCU, placeMo, currentNets, dirOf as folderOf, isModelicaDoc, isSymbolDoc, loadSymbols, moSet, nextInst, openClass, openFaceplate, openInstance, powerMode, powerName, probe, probeMode, recentMo, shownGoing, shownPrefix, shownRun, simulate, usedMo, useS, useStatus } from "./store";
import { useProblems } from "./problems";
import { BADGE, useProofMarks } from "./RequirementsPanel";
import { pinSide, rankClasses, type MoClass } from "./catalog";
import { useMoClasses } from "./moClasses";
import { copySelection, deleteSelection, duplicate, newItem, pasteClipboard, transform } from "./actions";
import { ANALYSIS, ANY_ANALYSIS, analysisOptions, continuation, si } from "./spice";
import { openMenu, type MenuItem } from "./Menu";
import { useSize } from "./lib/useSize";
import { cn } from "@/lib/utils";
import { inlineStyles, saveSvg, withLightTheme } from "./svgExport";
import { DOMAINS, domainOfColor, domainStyle, inkVars, mainDomain } from "./domains";
import { fixedInk, roleOfColor, roleVar } from "./palette";
import { heatColor, lineLive, lineRefs, ON_COLOR, type LineLive } from "./lines";
import { usePick } from "./lib/usePick";

type View = { x: number; y: number; k: number };

/** The diagram as last drawn: what overlays (faceplates) are placed around. */
let drawn: { items: Item[]; lib: Lib; view: View } | null = null;
/** What the operator picture leaves shown (undefined: all): Select all takes only that. */
let pictureShows: ((it: Item) => boolean) | undefined;
export const isShown = (it: Item) => !pictureShows || pictureShows(it);
/** A part or connection as the operator picture names it: its name, its ends. */
const pictureKey = (it: Item) => (it.t === "sym" ? `s ${it.attrs.InstName ?? ""}` : it.t === "conn" ? `c ${it.a} ${it.b}` : "");
/** The diagram's components on the canvas (pixels from its top left), by name. */
export function componentsOnScreen(): Map<string, Box> {
  if (!drawn) return new Map();
  const { items, lib, view } = drawn, left = leftLabels(items);
  return new Map(items.flatMap((it): [string, Box][] => {
    const b = it.t === "sym" && it.attrs.InstName ? box(it, lib, left) : null;
    return b ? [[(it as Extract<Item, { t: "sym" }>).attrs.InstName!, [b[0] * view.k + view.x, b[1] * view.k + view.y, b[2] * view.k + view.x, b[3] * view.k + view.y]]] : [];
  }));
}
type Drag =
  | { k: "pan"; sx: number; sy: number; vx: number; vy: number; moved: boolean }
  | { k: "move"; start: Pt; plan: (dx: number, dy: number) => Item[]; moved: boolean; index: number; at: Pt; base: Item[]; pin?: number }
  | { k: "box"; start: Pt; end: Pt }
  /** LTspice's differential probe: red on wire/label `from`, black on what the pointer is over */
  | { k: "diff"; from: number; to: number; at: Pt; base: Item[]; sx: number; sy: number; far: number; moved: boolean }
  /** an icon graphic's point dragged: which graphic, which of its grips, where it is now */
  | { k: "vertex"; index: number; j: number; base: Item[]; moved: boolean; at: Pt }
  /** a Modelica connection's segment dragged across its way: which connection, which segment of its
   *  line `pts` as it was, where it is now */
  | { k: "seg"; index: number; j: number; pts: Pt[]; base: Item[]; moved: boolean; at: Pt }
  /** an icon's rectangle, ellipse or text drawn from corner to corner */
  | { k: "shape"; kind: string; start: Pt; end: Pt; base: Item[] }
  /** a Modelica part resized by a corner: about its centre `c`, from its size `k0` with the corner
   *  `r0` from it; `now` its size now */
  | { k: "size"; index: number; base: Item[]; c: Pt; r0: number; k0: Pt; now: Pt };

/** A part at size `k` (its extent against the standard ±10: tenths, at least 0.2). */
const sized = (it: Extract<Item, { t: "sym" }>, [kx, ky]: Pt) => ({ ...it, attrs: { ...it.attrs, MoScale: `${kx} ${ky}` } });

type Drawing = Extract<Item, { t: "draw" }>;
/** An icon graphic's grips, the points to drag: a line's and a polygon's own, the four corners of
 *  a rectangle's, ellipse's or text's extent. */
const grips = (it: Drawing): Pt[] => (it.kind === "LINE" || it.kind === "POLYGON" ? pairs(it.p) : [[it.p[0], it.p[1]], [it.p[2], it.p[1]], [it.p[2], it.p[3]], [it.p[0], it.p[3]]]);
/** Grip `j` of an icon graphic dragged to `g`. */
function gripTo(it: Drawing, j: number, g: Pt): Drawing {
  const p = [...it.p];
  if (it.kind === "LINE" || it.kind === "POLYGON") [p[2 * j], p[2 * j + 1]] = g;
  else [p[j === 0 || j === 3 ? 0 : 2], p[j < 2 ? 1 : 3]] = g;
  return { ...it, p };
}
/** A new graphic of a Modelica icon over `p`: as the editor writes one, drawn so (its properties
 *  to change in the Properties). */
const NEW_GRAPHIC: Record<string, [string, MoShape["k"]]> = {
  RECTANGLE: ["Rectangle(extent = {{0, 0}, {0, 0}}, lineColor = {63, 63, 70})", "rect"],
  CIRCLE: ["Ellipse(extent = {{0, 0}, {0, 0}}, lineColor = {63, 63, 70})", "ellipse"],
  POLYGON: ["Polygon(points = {{0, 0}, {0, 0}}, lineColor = {63, 63, 70}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)", "poly"],
  TEXT: ["Text(extent = {{0, 0}, {0, 0}}, textString = \"Text\", textColor = {63, 63, 70})", "text"],
};
const newGraphic = (kind: string, p: number[]): Drawing => ({
  t: "draw", kind, width: "Normal", p, src: NEW_GRAPHIC[kind][0],
  mo: { k: NEW_GRAPHIC[kind][1], p, stroke: [63, 63, 70], w: 1.6, ...(kind === "POLYGON" && { fill: [255, 255, 255] as [number, number, number] }), ...(kind === "TEXT" && { text: "Text", w: 1 }) },
});

// SwiftFlow viewport constants (Models/Viewport.swift, FitViewOptions.swift)
const MIN_ZOOM = 0.1, MAX_ZOOM = 6, FIT_PADDING = 80, FIT_MAX = 2.5, ZOOM_STEP = 1.2;
const clampZoom = (k: number) => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, k));

const cursorSvg = (body: string) =>
  `url("data:image/svg+xml,${encodeURIComponent(`<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24'>${body}</svg>`)}") 1 23, crosshair`;
/** The voltage probe, its tip at (1, 23): red, or black for a differential probe's reference */
const probeGlyph = (color: string) => `<path d='M2 22 L9 15' stroke='white' stroke-width='4'/><path d='M2 22 L9 15' stroke='${color}' stroke-width='2'/><path d='M8 16 L18 6 L21 9 L11 19 Z' fill='${color}' stroke='white' stroke-width='1'/>`;
const PROBE_V = cursorSvg(probeGlyph("#e0573a"));
const PROBE_I = cursorSvg("<circle cx='13' cy='11' r='7' fill='none' stroke='#d9a441' stroke-width='3'/><path d='M2 22 L8 16' stroke='#d9a441' stroke-width='2'/><path d='M13 6 v10 M10 13 l3 3 l3 -3' stroke='white' fill='none' stroke-width='1.5'/>");

function arcPath(p: number[]) {
  const [x1, y1, x2, y2] = p;
  const cx = (x1 + x2) / 2, cy = (y1 + y2) / 2, rx = Math.abs(x2 - x1) / 2 || 1, ry = Math.abs(y2 - y1) / 2 || 1;
  const [a0, d] = arcSpan(p), a1 = a0 - d;
  const at = (a: number) => `${cx + rx * Math.cos(a)} ${cy + ry * Math.sin(a)}`;
  // (the whole ellipse: one SVG arc cannot end where it starts, so two halves)
  if (d > 2 * Math.PI - 1e-9) return `M${at(a0)} A${rx} ${ry} 0 1 0 ${at(a0 + Math.PI)} A${rx} ${ry} 0 1 0 ${at(a0)}`;
  return `M${at(a0)} A${rx} ${ry} 0 ${d > Math.PI ? 1 : 0} 0 ${at(a1)}`;
}

/** One <g> per library symbol in <defs>; instances are <use>. Attributes must sit on the
 *  referenced element itself: <use> clones inherit from the <use>, not from <defs>. */
/** LTspice line styles after the coordinates: 1 dash, 2 dot, 3 dash-dot, 4 dash-dot-dot (screen px). */
const DASH: Record<number, string> = { 1: "5 4", 2: "1 3", 3: "5 3 1 3", 4: "5 3 1 3 1 3" };

/** A symbol's shape: line, rect, circle or arc, then its style. */
/** One shape of a symbol (its .asy's LINE, RECT, CIRCLE, ARC). */
export function shapeEl(k: string, p: number[], key: number | string) {
  const s = { vectorEffect: "non-scaling-stroke", strokeDasharray: DASH[p[k === "arc" ? 8 : 4]] } as const;
  return k === "line" ? <line key={key} {...s} x1={p[0]} y1={p[1]} x2={p[2]} y2={p[3]} />
  : k === "rect" ? <rect key={key} {...s} x={Math.min(p[0], p[2])} y={Math.min(p[1], p[3])} width={Math.abs(p[2] - p[0])} height={Math.abs(p[3] - p[1])} />
  : k === "circle" ? <ellipse key={key} {...s} cx={(p[0] + p[2]) / 2} cy={(p[1] + p[3]) / 2} rx={Math.abs(p[2] - p[0]) / 2} ry={Math.abs(p[3] - p[1]) / 2} />
  : <path key={key} {...s} d={arcPath(p)} />;
}

/** A schematic's own drawing: the very outline it is picked and boxed by (geom's outline: a
 *  polyline, a circle's or an arc's curve in 64 segments), so what is seen is what is hit. */
const drawEl = (it: Extract<Item, { t: "draw" }>) => (
  <polyline points={outline(it).map((q) => q.join(",")).join(" ")} vectorEffect="non-scaling-stroke" strokeDasharray={DASH[it.style ?? 0]} strokeLinejoin="round" />
);

/** White fills as the theme's paper (an icon's white body stays a body in the dark); a domain's color
 *  as the domain's, a color of the library's palette (ISA-101, #24) as its role's, in either theme:
 *  in the Fabelica library's icons only (`isa`), the MSL's greys are not the palette's. */
const hexOf = (c: number[]) => `#${c.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
const rgb = (c?: number[], isa?: boolean) => {
  if (!c) return "none";
  if (c[0] + c[1] + c[2] > 3 * 245) return "var(--sch-paper)";
  const hex = hexOf(c), d = domainOfColor.get(hex), r = isa ? roleOfColor.get(hex) : undefined;
  return d ? `var(--dom-${d}, rgb(${c.join(",")}))` : r ? `var(${roleVar(r)}, rgb(${c.join(",")}))` : `rgb(${c.join(",")})`;
};
/** Near-black lines in the theme's color (Modelica icons are drawn for white paper); not an alarm's
 *  number on its color. */
const ink = (c?: number[], isa?: boolean) => (c && c[0] + c[1] + c[2] < 3 * 80 && !(isa && fixedInk.has(hexOf(c))) ? "currentColor" : rgb(c, isa));
const pts = (p: number[]) => pairs(p).map((q) => q.join(",")).join(" ");

/** A graphic of the icon being edited: in its own colors, where it is now (selected: its outline
 *  too, dashed). */
function moDraw(it: Drawing, sel: boolean) {
  const look = { ...it.mo!, p: it.p }, [x1, y1, x2, y2] = it.p;
  const body = look.k === "text"
    ? <text x={(x1 + x2) / 2} y={(y1 + y2) / 2} textAnchor="middle" dominantBaseline="central" fill={ink(look.stroke)} stroke="none" fontSize={Math.max(8, Math.abs(y2 - y1) * 0.7)}>{look.text}</text>
    : moEl(look, 0);
  return <g strokeLinecap="round" strokeLinejoin="round">{body}{sel && <g stroke="var(--selection)" strokeDasharray="4 3" fill="none">{drawEl(it)}</g>}</g>;
}

/** A shape of a Modelica icon in its own colors; `upright`: a text turned back to be read, as the
 *  part is mirrored (M0), half turned (R180) or both (M180); `dom`: a connector's look, of that
 *  domain (its colors: the domain's, if the sheet draws it in ink). */
/** A value's number and its unit, a right-aligned text and a left-aligned one beside it on one line
 *  (the library's live values, ISA-101's colors for each, #24): one text of two colors, centered where
 *  they meet, so that a part drawn mirrored or turned keeps them in their order. */
function pairTexts(ms: MoShape[], isa?: boolean): MoShape[] {
  if (!isa) return ms; // (the library's icons only: another's texts as they are)
  const out: MoShape[] = [];
  for (let i = 0; i < ms.length; i++) {
    const a = ms[i], b = ms[i + 1];
    if (a.k === "text" && b?.k === "text" && !a.off && !b.off && !/%(%|\{|[A-Za-z_])/.test((a.text ?? "") + (b.text ?? "")) && a.align === "right" && b.align === "left" && a.p[1] === b.p[1] && a.p[3] === b.p[3] && !a.dyn?.some(([k]) => k === "extent")) {
      const at = (Math.max(a.p[0], a.p[2]) + Math.min(b.p[0], b.p[2])) / 2;
      // (its unit drawn with its number only: in the design, the number not worked out, no lone "%")
      out.push({ ...a, p: [Math.min(a.p[0], a.p[2]), a.p[1], Math.max(b.p[0], b.p[2]), a.p[3]], align: undefined, unit: { text: b.text ?? "", stroke: b.stroke, at } });
      i++;
    } else out.push(a);
  }
  return out;
}

function moEl(m: MoShape, key: number | string, upright?: string, dom?: string, isa?: boolean) {
  const tint = (v: string) => (dom && v.startsWith("rgb(") ? `var(--dom-${dom}, ${v})` : v);
  // (its thickness as drawn: with the zoom --k and the part's size --s, as a drawing's; never under a
  // pixel, so that it shows when zoomed far out)
  const s = { stroke: tint(ink(m.stroke, isa)), style: { strokeWidth: `max(1px, calc(${m.w}px * var(--k, 1) * var(--s, 1)))` }, strokeDasharray: m.dash ? "5 4" : undefined, vectorEffect: "non-scaling-stroke", fill: tint(rgb(m.fill, isa)) } as const;
  const [x1, y1, x2, y2] = m.p;
  switch (m.k) {
    case "line": return <polyline key={key} points={pts(m.p)} {...s} fill="none" />;
    case "poly": return <polygon key={key} points={pts(m.p)} {...s} />;
    case "rect": return <rect key={key} x={Math.min(x1, x2)} y={Math.min(y1, y2)} width={Math.abs(x2 - x1)} height={Math.abs(y2 - y1)} rx={m.r} {...s} />;
    case "ellipse": return <ellipse key={key} cx={(x1 + x2) / 2} cy={(y1 + y2) / 2} rx={Math.abs(x2 - x1) / 2} ry={Math.abs(y2 - y1) / 2} {...s} />;
    case "image": return <image key={key} href={m.src} x={Math.min(x1, x2)} y={Math.min(y1, y2)} width={Math.abs(x2 - x1)} height={Math.abs(y2 - y1)} preserveAspectRatio="none" style={{ imageRendering: "pixelated" }} />;
    case "text": {
      // (at least 9 px on screen: the part's size --s and the zoom --k, set where it is drawn)
      const fs = Math.min(Math.abs(y2 - y1) * 0.7, 14);
      // (aligned at its extent's left or right edge, a value's number and its unit side by side; a
      // part drawn mirrored or turned has its texts turned back upright about that anchor, so that the
      // pair stays in its order; mirrored left to right (M0, R180), an aligned one's anchor is the
      // other edge, the one that is left (right) on the screen, and it stays in its extent)
      const flip = upright === "M0" || upright === "R180", lo = Math.min(x1, x2), hi = Math.max(x1, x2);
      const cy = (y1 + y2) / 2, cx = m.unit ? m.unit.at : m.align === "left" ? (flip ? hi : lo) : m.align === "right" ? (flip ? lo : hi) : (x1 + x2) / 2;
      const back = upright === "M0" ? "scale(-1 1)" : upright === "R180" ? "rotate(180)" : upright === "M180" ? "scale(1 -1)" : "";
      return <text key={key} x={cx} y={cy} transform={back ? `translate(${cx} ${cy}) ${back} translate(${-cx} ${-cy})` : undefined} textAnchor={m.unit || !m.align ? "middle" : m.align === "left" ? "start" : "end"} dominantBaseline="central" fill={ink(m.stroke, isa)} stroke="none" style={{ fontSize: `clamp(${fs}px, calc(9px / (var(--k, 1) * var(--s, 1))), ${fs * 2.5}px)` }}>{m.text}{m.unit?.text && m.text ? <tspan fill={ink(m.unit.stroke, isa)} dominantBaseline="central">{` ${m.unit.text}`}</tspan> : null}</text>;
    }
  }
}

/** Drawn for an export, as it would print: no run's values, no controls. */
const Printing = createContext(false);

/** An input signal's operator control while a run goes (in the diagram): a
 *  switch for a binary one, a slider over its min … max for an analog one (without them 0 … its
 *  start value, 1 at least: an input to steer by hand declares its range). */
function SignalControl({ name, x, y, mods }: { name: string; x: number; y: number; mods: string }) {
  const printing = useContext(Printing);
  // (a string: the same while nothing changes)
  const state = useS((s) => {
    const k = s.mo && !s.mo.done && s.mo.id === s.sim?.run?.id ? s.sim?.signals?.findIndex((g) => g.name === name && g.input) ?? -1 : -1;
    return k < 0 ? null : `${s.sim!.signals![k].boolean ? "b" : "r"}${s.mo!.values[k] ?? 0}`;
  });
  if (!state || printing) return null;
  const v = Number(state.slice(1)), stop = { onPointerUp: (e: React.SyntheticEvent) => e.stopPropagation(), onDoubleClick: (e: React.SyntheticEvent) => e.stopPropagation(), onContextMenu: (e: React.SyntheticEvent) => e.stopPropagation() };
  if (state[0] === "b") {
    return (
      <g {...stop} role="switch" aria-checked={!!v} aria-label={name} style={{ cursor: "pointer" }} onPointerDown={(e) => (e.stopPropagation(), moSet(name, v ? 0 : 1))}>
        <rect x={x - 15} y={y - 8} width={30} height={16} rx={8} fill={v ? "var(--selection)" : "var(--sch-paper)"} stroke="var(--selection)" strokeWidth={1.5} />
        <circle cx={v ? x + 7 : x - 7} cy={y} r={5} fill={v ? "var(--sch-paper)" : "var(--selection)"} stroke="none" />
      </g>
    );
  }
  const num = (k: string, d: number) => ((m) => (m ? Number(m[1]) : d))(new RegExp(`\\b${k}\\s*=\\s*(-?[\\d.]+(?:[eE][-+]?\\d+)?)`).exec(mods));
  // (without a max: up to its start value, 1 at least; not up to its value now, or the range shrinks with every move down)
  const lo = num("min", 0), hi = Math.max(num("max", Math.max(1, num("start", 0))), lo + 1e-9), w = 72;
  const at = (e: React.PointerEvent<SVGGElement>) => {
    const r = e.currentTarget.querySelector("rect")!.getBoundingClientRect(), f = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
    moSet(name, lo + Math.round(f * 100) / 100 * (hi - lo));
  };
  const f = Math.max(0, Math.min(1, (v - lo) / (hi - lo)));
  return (
    <g {...stop} role="slider" aria-label={name} aria-valuemin={lo} aria-valuemax={hi} aria-valuenow={v} style={{ cursor: "ew-resize" }}
      onPointerDown={(e) => (e.stopPropagation(), e.currentTarget.setPointerCapture(e.pointerId), at(e))} onPointerMove={(e) => e.buttons & 1 && (e.stopPropagation(), at(e))}>
      <rect x={x - w / 2} y={y - 8} width={w} height={16} fill="transparent" stroke="none" />
      <line x1={x - w / 2} y1={y} x2={x + w / 2} y2={y} stroke="var(--selection)" strokeWidth={3} strokeOpacity={0.35} />
      <line x1={x - w / 2} y1={y} x2={x - w / 2 + f * w} y2={y} stroke="var(--selection)" strokeWidth={3} />
      <circle cx={x - w / 2 + f * w} cy={y} r={6} fill="var(--sch-paper)" stroke="var(--selection)" strokeWidth={2} />
    </g>
  );
}

/** A Modelica icon's `%name` texts, upright wherever the part turns (the rest is in its <use>); a
 *  connector placed in the diagram (a coupling signal, one unnamed pin) is named above it. */
function MoNames({ it, def }: { it: Extract<Item, { t: "sym" }>; def: SymbolDef }) {
  const [kx, ky] = scaleOf(it);
  if (def.pins.length === 1 && !def.pins[0].name) {
    // (where its line is not: an input's behind its tip, an output's ahead of it)
    // ponytail: input or output by the class's name (RealInput, BooleanOutput …), not its causality
    const bb = symBox(it, def), [dx, dy] = xform(it.rot, 1, 0), s = signalOf(it.sym)?.input === false ? 1 : -1, [ux, uy] = [dx * s, dy * s];
    const x = (bb[0] + bb[2]) / 2 + ux * ((bb[2] - bb[0]) / 2 + 6), y = (bb[1] + bb[3]) / 2 + uy * ((bb[3] - bb[1]) / 2 + 6);
    // (its control beside it, across its direction: below a level one, right of an upright one)
    const [cx, cy] = [(bb[0] + bb[2]) / 2, (bb[1] + bb[3]) / 2], [px, py] = dy ? [(bb[2] - bb[0]) / 2 + 46, 0] : [0, (bb[3] - bb[1]) / 2 + 16];
    return (<>
      <text x={x} y={y} stroke="none" textAnchor={ux > 0 ? "start" : ux < 0 ? "end" : "middle"} dominantBaseline={uy > 0 ? "hanging" : uy < 0 ? "auto" : "central"}
        className="fill-[var(--sch-label)] font-mono" style={{ fontSize: "clamp(12px, calc(9px / var(--k, 1)), 28px)" }}>{it.attrs.InstName}</text>
      <SignalControl name={it.attrs.InstName ?? ""} x={cx + px} y={cy + py} mods={it.attrs.Modifiers ?? ""} />
    </>);
  }
  // (%name, %class, %R: a parameter's value as the instance sets it, else its class's default)
  // (its own modifiers at their top level: `T = {1, 2}` whole, `x(k = 2)` no k of its own)
  const mods = modifiers(it.attrs.Modifiers ?? "");
  const value = (p: string) => mods.find((m) => m.startsWith(p) && /^\s*=/.test(m.slice(p.length)))?.replace(/^[^=]*=/, "").trim() ?? def.params?.find(([n]) => n === p)?.[1];
  const fill = (t: string) => t.replace(/%%|%\{([\w.]+)\}|%([A-Za-z_][\w.]*)/g, (m, a?: string, b?: string) => {
    const n = a ?? b;
    // (an enumeration's literal by its own name, as other tools show it: PI, not
    // Modelica.Blocks.Types.SimpleController.PI)
    const v = value(n!);
    // (a string's text without its quotes)
    return m === "%%" ? "%" : n === "name" ? it.attrs.InstName ?? "" : n === "class" ? it.sym.split(".").pop()! : v === undefined ? m : def.enums?.includes(n!) && /^\.?[\w.]+$/.test(v) ? v.split(".").pop()! : /^"[^"]*"$/.test(v) ? v.slice(1, -1) : v;
  });
  // (one its class shows only where its parameters say, `visible = DynamicSelect(false, WaitTime > 0)`:
  // as the design has it, the part's values alone, so that a run does not make it come and go)
  const get = paramsOf(it, def);
  const shown = (m: MoShape) => {
    const e = m.dyn?.find(([a]) => a === "visible")?.[1], n = e ? parseMo(e) : null, v = n ? evalMo(n, get) : undefined;
    return typeof v === "number" ? v !== 0 : !m.off;
  };
  return (
    <g stroke="none" className="fill-[var(--sch-label)]" style={{ fontSize: "clamp(13px, calc(10px / var(--k, 1)), 30px)" }} textAnchor="middle" dominantBaseline="central">
      {def.mo!.filter((m) => m.k === "text" && m.text?.includes("%") && shown(m)).map((m, k) => {
        const [dx, dy] = xform(it.rot, ((m.p[0] + m.p[2]) / 2) * kx, ((m.p[1] + m.p[3]) / 2) * ky);
        return <text key={k} x={it.x + dx} y={it.y + dy} className={m.text!.includes("%name") ? undefined : "fill-[var(--text-secondary)]"} style={m.text!.includes("%name") ? undefined : { fontSize: "clamp(11px, calc(9px / var(--k, 1)), 26px)" }}>{fill(m.text!)}</text>;
      })}
    </g>
  );
}

/** The domain of a connector's look (an icon's other shapes: none). */
// (a conditional connector's too, its look drawn where it is on: `cond_pins`)
const pinOf = (def: SymbolDef, name?: string) => (name ? def.pins.find((p) => p.name === name) ?? def.cond_pins?.find((p) => p.name === name) : undefined);
const domOf = (def: SymbolDef, m: MoShape) => pinOf(def, m.pin)?.domain;

/** (a symbol's texts are drawn by each part, upright: see SymTexts) */
function SymbolGraphics({ def }: { def: SymbolDef }) {
  // (a part with a vector connector is drawn by itself, never by its <use>: see ItemView)
  if (def.mo?.length) return <g id={`sym-${def.name}`} strokeLinecap="round" strokeLinejoin="round">{def.mo.filter((m) => !m.text?.includes("%") && !m.off).map((m, k) => moEl(m, k, undefined, domOf(def, m), def.isa))}</g>;
  return (
    <g id={`sym-${def.name}`} fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round">
      {def.shapes.map(([k, p], i) => shapeEl(k, p, i))}
    </g>
  );
}

/** A class's icon as the component library shows it: in its own colors, its connectors named
 *  (`labels`), connector `hi` marked; a SPICE symbol: its drawing. */
export function ClassIcon({ def, hi, labels = true, className }: { def: SymbolDef; hi?: string | null; labels?: boolean; className?: string }) {
  const xs: number[] = [], ys: number[] = [];
  const shown = (def.mo ?? []).filter((m) => !m.text?.includes("%") && !m.off);
  for (const m of shown) for (let k = 0; k + 1 < m.p.length; k += 2) xs.push(m.p[k]), ys.push(m.p[k + 1]);
  for (const [, p] of def.mo ? [] : def.shapes) for (let k = 0; k + 3 < p.length; k += 2) xs.push(p[k]), ys.push(p[k + 1]);
  for (const p of def.pins) xs.push(p.x), ys.push(p.y);
  if (!xs.length) xs.push(-80, 80), ys.push(-80, 80);
  const pad = labels ? 34 : 8, x0 = Math.min(...xs) - pad, y0 = Math.min(...ys) - pad;
  const anchor = { left: "end", right: "start", top: "middle", bottom: "middle" } as const;
  return (
    <svg viewBox={`${x0} ${y0} ${Math.max(...xs) + pad - x0} ${Math.max(...ys) + pad - y0}`} className={className} color="var(--sch-symbol)" role="img" aria-label={`icon of ${def.name}`}>
      <g strokeLinecap="round" strokeLinejoin="round" style={{ "--k": 1, "--s": 1 } as React.CSSProperties}>
        {def.mo ? shown.map((m, k) => moEl(m, k, undefined, domOf(def, m), def.isa)) : <g fill="none" stroke="currentColor" strokeWidth={1.6}>{def.shapes.map(([k, p], j) => shapeEl(k, p, j))}</g>}
      </g>
      {labels && def.pins.map((p) => {
        const side = def.pins.length > 1 ? pinSide(def, p) : "top", on = hi === p.name;
        const [dx, dy] = { left: [-10, 0], right: [10, 0], top: [0, -12], bottom: [0, 20] }[side];
        return (
          <g key={p.name} stroke="none">
            {on && <circle cx={p.x} cy={p.y} r={14} fill="var(--selection)" fillOpacity={0.35} />}
            {p.name && <text x={p.x + dx} y={p.y + dy} fontSize={15} textAnchor={anchor[side]} dominantBaseline={side === "left" || side === "right" ? "middle" : "auto"}
              className={on ? "fill-[var(--selection)]" : "fill-[var(--text-secondary)]"}>{p.name}</text>}
          </g>
        );
      })}
    </svg>
  );
}

/** A symbol's TEXT lines (≥1, 1D …), placed as the part is turned but upright, never mirrored. */
export function SymTexts({ def, it }: { def: SymbolDef; it: Extract<Item, { t: "sym" }> }) {
  return (
    <g fill="currentColor" stroke="none">
      {def.texts?.map(([x, y, just, size, t], i) => {
        const [dx, dy] = xform(it.rot, x, y), [px, py] = [it.x + dx, it.y + dy];
        // (Left: the text runs from x to the right; turned or mirrored, where that right now points;
        // LTspice's VLeft …: upwards, the text turned; Top/Bottom: below/above the point)
        const j = just.replace(/^v/i, "");
        const run = /^left/i.test(j) ? 1 : /^right/i.test(j) ? -1 : 0;
        // (a vertical text runs up the symbol: on a turned part, maybe across; drawn upright then)
        const [hx, hy] = /^v/i.test(just) ? xform(it.rot, 0, -1) : [0, 0];
        // (still vertical: drawn reading upwards; turned over, R180, its anchor on the other side)
        const v = /^v/i.test(just) && hx === 0, turned = v ? (hy > 0 ? -run : run) : /^v/i.test(just) ? hx * run : xform(it.rot, run, 0)[0];
        const ux = turned === 0 ? run : turned; // (the run now vertical: as written)
        return (
          <text key={i} x={px} y={py} fontSize={8 + 3 * size} transform={v ? `rotate(-90 ${px} ${py})` : undefined}
            dominantBaseline={/^top/i.test(j) ? "hanging" : /^bottom/i.test(j) ? "auto" : "middle"}
            textAnchor={ux > 0 ? "start" : ux < 0 ? "end" : "middle"}>{t}</text>
        );
      })}
    </g>
  );
}


/** A Modelica part's connectors named in the design, small, beside each where a connection leaves
 *  it (above it, on the left and right; right of it, at the top and bottom): where to connect what
 *  (`hide`: those a running diagram leaves out, unnamed too). */
function PortLabels({ it, def, hide }: { it: Extract<Item, { t: "sym" }>; def: SymbolDef; hide?: Set<string> }) {
  const named = instPins(it, def), at = pins(it, def);
  if (named.length < 2 && !named[0]?.name) return null; // (the diagram's own connector: its name is its label)
  const [x0, y0, x1, y1] = symBox(it, def);
  // (each one's side: the box's edge nearest it; on a side, the labels no taller than the
  // connectors are apart, so stacked inputs keep theirs apart)
  const side = at.map(([x, y]) => [x - x0, x1 - x, y - y0, y1 - y].reduce((b, d, j, a) => (d < a[b] ? j : b), 0));
  const gap = [0, 1, 2, 3].map((s) => {
    const along = at.filter((_, k) => side[k] === s && named[k].name).map(([x, y]) => (s < 2 ? y : x)).sort((a, b) => a - b);
    return along.slice(1).reduce((g, v, k) => Math.min(g, v - along[k] || g), Infinity);
  });
  return (
    <g stroke="var(--sch-paper)" strokeWidth={2.5} paintOrder="stroke" strokeLinejoin="round" className="fill-[var(--text-secondary)]">
      {named.map((p, k) => {
        if (!p.name || hide?.has(p.el ?? p.name)) return null;
        const [x, y] = at[k], s = side[k], cap = Math.max(3, Math.min(11, gap[s] * 0.9));
        const [tx, ty, anchor, base] = (s === 0 ? [x - 10, y - 1.5, "end", "auto"] : s === 1 ? [x + 10, y - 1.5, "start", "auto"] : s === 2 ? [x + 9, y - 3, "start", "auto"] : [x + 9, y + 3, "start", "hanging"]) as [number, number, "start" | "end", "auto" | "hanging"];
        return <text key={p.name} x={tx} y={ty} textAnchor={anchor} dominantBaseline={base} style={{ fontSize: `clamp(3px, min(calc(8.5px / var(--k, 1)), ${cap.toFixed(1)}px), 11px)` }}>{p.name}</text>;
      })}
    </g>
  );
}

/** An input bound by a modifier (`U = HAND_L or HAND_R`): its expression at its pin, a short line out to
 *  it, as a function block diagram writes a variable at a block's input; a long one cut short, whole on
 *  hover. */
function BoundInputs({ it, def }: { it: Extract<Item, { t: "sym" }>; def: SymbolDef }) {
  const named = instPins(it, def), at = pins(it, def);
  if (named.length === 1 && !named[0].name) return null; // (the diagram's own connector: nothing bound at it)
  const mods = modifiers(it.attrs.Modifiers ?? "");
  const whole = (n: string) => mods.find((m) => m.startsWith(n) && /^\s*=/.test(m.slice(n.length)))?.replace(/^[^=]*=/, "").trim();
  // (an array input's pin X[k]: element k of a binding X = {a, b}, split at its top-level commas)
  const bound = (n: string) => {
    const a = /^(.+)\[(\d+)\]$/.exec(n), e = a ? whole(a[1]) : whole(n);
    if (!a || !e?.startsWith("{") || !e.endsWith("}")) return a ? undefined : e;
    const parts: string[] = [];
    let depth = 0, from = 1;
    for (let i = 1; i < e.length - 1; i++) {
      if ("({[".includes(e[i])) depth++;
      else if (")}]".includes(e[i])) depth--;
      else if (e[i] === "," && depth === 0) parts.push(e.slice(from, i).trim()), (from = i + 1);
    }
    parts.push(e.slice(from, -1).trim());
    return parts[+a[2] - 1];
  };
  const [x0, y0, x1, y1] = symBox(it, def);
  return (
    <g className="fill-[var(--text)] font-mono" stroke="none">
      {named.map((p, k) => {
        const e = p.dir === "in" && p.name ? bound(p.name) : undefined;
        if (!e) return null;
        const [x, y] = at[k], s = [x - x0, x1 - x, y - y0, y1 - y].reduce((b, d, j, a) => (d < a[b] ? j : b), 0);
        const [ux, uy] = [[-1, 0], [1, 0], [0, -1], [0, 1]][s], len = 24;
        // (the requirements' logic functions by their own names: implies(…), not the library's path)
        const shown = e.replace(/\bFabelica\.Automation\.Requirements\./g, ""), short = shown.length > 40 ? `${shown.slice(0, 39)}…` : shown;
        return (
          <g key={p.name}>
            <title>{`${p.name} = ${e}`}</title>
            <line x1={x} y1={y} x2={x + ux * len} y2={y + uy * len} stroke="var(--sch-wire)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
            <text x={x + ux * (len + 4)} y={y + uy * (len + 4)} textAnchor={ux < 0 ? "end" : ux > 0 ? "start" : "middle"} dominantBaseline={uy < 0 ? "auto" : uy > 0 ? "hanging" : "central"}
              style={{ fontSize: "clamp(9px, calc(9px / var(--k, 1)), 24px)" }}>{short}</text>
          </g>
        );
      })}
    </g>
  );
}

/** A linear analysis point on a connection: a badge on its longest segment, u an
 *  input perturbation, y an output measurement, L the loop opened there (its line broken). */
function AnalysisMark({ pts, ap }: { pts: Pt[]; ap: "in" | "out" | "loop" }) {
  let k = 0;
  for (let j = 1; j < pts.length - 1; j++) if (Math.hypot(pts[j + 1][0] - pts[j][0], pts[j + 1][1] - pts[j][1]) > Math.hypot(pts[k + 1][0] - pts[k][0], pts[k + 1][1] - pts[k][1])) k = j;
  if (pts.length < 2) return null;
  const [[x1, y1], [x2, y2]] = [pts[k], pts[k + 1]], [mx, my] = [(x1 + x2) / 2, (y1 + y2) / 2];
  const len = Math.hypot(x2 - x1, y2 - y1) || 1, [ux, uy] = [(x2 - x1) / len, (y2 - y1) / len];
  return (
    <g aria-label={`analysis point: ${ap === "in" ? "input" : ap === "out" ? "output" : "loop"}`}>
      {/* (a loop: its line broken either side of the badge) */}
      {ap === "loop" && [-1, 1].map((s) => <line key={s} x1={mx + s * 12 * ux - 5 * uy} y1={my + s * 12 * uy + 5 * ux} x2={mx + s * 12 * ux + 5 * uy} y2={my + s * 12 * uy - 5 * ux} stroke="var(--series-2)" strokeWidth={2} />)}
      <circle cx={mx} cy={my} r={7} fill="var(--sch-paper)" stroke="var(--series-2)" strokeWidth={1.5} />
      <text x={mx} y={my} textAnchor="middle" dominantBaseline="central" stroke="none" fill="var(--series-2)" fontSize={9} fontWeight={700}>{ap === "in" ? "u" : ap === "out" ? "y" : "L"}</text>
    </g>
  );
}

/** InstName/Value labels: window anchors for upright symbols, above/below for rotated ones. */
function SymLabels({ it, def }: { it: Extract<Item, { t: "sym" }>; def?: SymbolDef }) {
  const inst = it.attrs.InstName ?? "", value = it.attrs.Value ?? def?.value ?? "";
  const extra = [it.attrs.Value2, it.attrs.SpiceLine].filter(Boolean).join(" ");
  const [dx, dy] = xform(it.rot, 1, 0);
  const bb = symBox(it, def);
  const cls = "fill-[var(--sch-label)] text-[13px]";
  if (dy !== 0 || !def) {
    const cx = (bb[0] + bb[2]) / 2;
    return (
      <g className={cls} textAnchor="middle">
        <text x={cx} y={bb[1] - 7}>{inst}</text>
        <text x={cx} y={bb[3] + 16}>{value}</text>
        {extra && <text x={cx} y={bb[3] + 32} className="text-[11px] fill-[var(--text-tertiary)]">{extra}</text>}
      </g>
    );
  }
  const at = (w: string, fy: number): Pt => {
    const win = def.windows[w];
    if (!win) return [dx > 0 ? bb[2] + 6 : bb[0] - 6, fy];
    const [wx, wy] = xform(it.rot, win[0], win[1]);
    return [it.x + wx, it.y + wy];
  };
  const a = at("0", (bb[1] + bb[3]) / 2 - 8), b = at("3", (bb[1] + bb[3]) / 2 + 8);
  return (
    <g className={cls} textAnchor={dx > 0 ? "start" : "end"} dominantBaseline="middle">
      <text x={a[0]} y={a[1]}>{inst}</text>
      <text x={b[0]} y={b[1]}>{value}</text>
      {extra && <text x={b[0]} y={b[1] + 15} className="text-[11px] fill-[var(--text-tertiary)]">{extra}</text>}
    </g>
  );
}

/** Where a pin's name goes from it (its LTspice justification), the text upright: LEFT starts
 *  right of the pin, TOP below it …; the vertical kinds as their direction says. */
const JUST: Record<string, Pt> = { LEFT: [1, 0], RIGHT: [-1, 0], TOP: [0, 1], BOTTOM: [0, -1], VLEFT: [0, -1], VRIGHT: [0, 1], VTOP: [1, 0], VBOTTOM: [-1, 0] };

/** Pin names: inside a generated subcircuit box, or where the symbol puts them (a block's ports,
 *  an IC's pins), kept upright whatever the rotation. */
function PinLabels({ it, def }: { it: Extract<Item, { t: "sym" }>; def: SymbolDef }) {
  const bb = symBox(it, def), cx = (bb[0] + bb[2]) / 2, cy = (bb[1] + bb[3]) / 2;
  return (
    <g stroke="none" className="fill-[var(--text-secondary)] font-mono text-[10px]">
      {def.pins.map((p, k) => {
        const [dx, dy] = xform(it.rot, p.x, p.y);
        const [x, y] = [it.x + dx, it.y + dy];
        if (!def.pin_labels) {
          const dir = JUST[p.just ?? ""];
          if (!dir || !p.name) return null;
          const [ux, uy] = xform(it.rot, dir[0], dir[1]), off = p.off || 8;
          return (
            <text key={k} x={x + ux * off} y={y + uy * off} dominantBaseline={uy > 0 ? "hanging" : uy < 0 ? "auto" : "central"}
              textAnchor={ux > 0 ? "start" : ux < 0 ? "end" : "middle"}>{p.name}</text>
          );
        }
        const ux = Math.sign(cx - x), uy = Math.sign(cy - y), horiz = Math.abs(cx - x) >= Math.abs(cy - y);
        return (
          <text key={k} x={x + (horiz ? ux * 36 : 0)} y={y + (horiz ? 0 : uy * 40)} dominantBaseline="central"
            textAnchor={horiz ? (ux > 0 ? "start" : "end") : "middle"}>{p.name}</text>
        );
      })}
    </g>
  );
}

/** A symbol's pin (a label with its PIN line): a square, and its name where the placed part shows it
 *  (faint where it does not). */
function Pin({ it, pin }: { it: Extract<Item, { t: "flag" }>; pin: NonNullable<ReturnType<typeof pinLine>> }) {
  const dir = JUST[pin.just], o = dir ? pin.off : 8; // (a hidden one's name, here only: beside its square)
  const [ux, uy] = dir ?? [1, -1];
  return (
    <g>
      <rect x={it.x - 3} y={it.y - 3} width={6} height={6} fill="none" />
      <text x={it.x + ux * o} y={it.y + uy * o} fill="currentColor" stroke="none" opacity={dir ? 1 : 0.55} className="font-mono text-[11px]"
        dominantBaseline={uy > 0 ? "hanging" : uy < 0 ? "auto" : "central"} textAnchor={ux > 0 ? "start" : ux < 0 ? "end" : "middle"}>{it.name}</text>
    </g>
  );
}

function Flag({ it, leftward }: { it: Extract<Item, { t: "flag" }>; leftward: boolean }) {
  const pin = pinLine(it.extra);
  if (pin) return <Pin it={it} pin={pin} />;
  if (it.name === "0") return <path d={`M${it.x - 16} ${it.y} H${it.x + 16} L${it.x} ${it.y + 16} Z`} fill="none" />;
  const [x, , x2] = labelRect(it, leftward), w = x2 - x;
  return (
    <g>
      <circle cx={it.x} cy={it.y} r={2.5} fill="currentColor" />
      {/* (a port, a pin of the schematic's block symbol: pointed at both ends) */}
      {portOf(it.extra) ? (
        <polygon points={`${x},${it.y} ${x + 6},${it.y - 10} ${x + w - 6},${it.y - 10} ${x + w},${it.y} ${x + w - 6},${it.y + 10} ${x + 6},${it.y + 10}`} fill="var(--surface-panel)" fillOpacity={0.85} />
      ) : (
        <rect x={x} y={it.y - 10} width={w} height={20} rx={3} fill="var(--surface-panel)" fillOpacity={0.85} />
      )}
      <text x={x + w / 2} y={it.y} textAnchor="middle" dominantBaseline="central" fill="currentColor" stroke="none" className="font-mono text-[12px]">{it.name}</text>
    </g>
  );
}

/** `conn`: a connection's line as drawn (connShape) and its domain; `sel`: drawn selected. */
const ItemView = memo(function ItemView({ it, lib, leftward, conn, sel, hide, shapes, ports, flow, on, heat }: { it: Shape; lib: Lib; leftward?: boolean; conn?: { pts: Pt[]; domain: string }; sel?: boolean; hide?: Set<string>; shapes?: MoShape[]; /** its connectors named (a diagram's design) */ ports?: boolean } & LineLive) {
  switch (it.t) {
    case "wire": return <line x1={it.x1} y1={it.y1} x2={it.x2} y2={it.y2} />;
    case "conn": {
      const d = domainStyle(conn?.domain ?? ""), pts = conn?.pts ?? pairs(it.p);
      // (a running diagram's: a true Binary signal solid in its color, a heat line in its temperature's,
      // a line without flow faint, one with flow marked its way)
      const color = sel ? "currentColor" : on ? ON_COLOR : heat !== undefined ? heatColor(heat) : d.color;
      return (<>
        <polyline points={pts.map((q) => q.join(",")).join(" ")} fill="none" strokeLinejoin="round" stroke={color} strokeWidth={on ? d.width + 1 : d.width} strokeDasharray={on ? undefined : d.dash} strokeOpacity={flow === 0 ? 0.35 : undefined} />
        {!!flow && <FlowMarks pts={pts} dir={flow} color={color} w={d.width} />}
        {(it.ap === "in" || it.ap === "out" || it.ap === "loop") && <AnalysisMark pts={pts} ap={it.ap} />}
      </>);
    }
    // (a Wide pen: heavier than the 1.6 of the group around it)
    case "draw": return it.mo ? moDraw(it, !!sel) : <g strokeWidth={/^wide$/i.test(it.width) ? 3 : undefined}>{drawEl(it)}</g>;
    case "flag": return <Flag it={it} leftward={!!leftward} />;
    case "text":
      return (
        <text x={it.x} y={it.y} fill="currentColor" stroke="none" className={cn("text-[13px]", it.directive ? "font-mono font-medium" : "italic")}>
          {textLines(it.text).map((l, i) => <tspan key={i} x={it.x} y={it.y + 17 * i}>{l}</tspan>)/* absolute y: some SVG renderers ignore tspan dy */}
        </text>
      );
    case "sym": {
      const def = defOf(lib, it), [kx, ky] = scaleOf(it);
      // (a conditional connector the component sets, a Prismatic's `axis`: its look besides its class's)
      // (its look once, a vector one's at each of its elements below, as a class's own)
      const condMo = def?.cond_pins?.length ? pinsOn(it, def).flatMap((p) => (p.cond ? p.mo ?? [] : [])) : [];
      // (its connectors' look the same size whatever its own: a tank twice as big, its ports not)
      const sized = (kx !== 1 || ky !== 1) && !!def?.mo?.some((m) => m.pin);
      const same = (x: number, y: number) => (sized ? `translate(${x} ${y}) scale(${1 / kx} ${1 / ky}) translate(${-x} ${-y})` : undefined);
      return (
        <g>
          {/* (`hide`: its connectors a running diagram leaves out; drawn itself, not its <use>) */}
          {/* (`shapes`: its graphics as a running diagram works them out, DynamicSelect) */}
          {/* (a vector connector, a tank's ports: its look at each of its elements) */}
          {/* (mirrored or half turned with texts of its own: drawn itself, its texts turned back) */}
          {def && (hide?.size || shapes || sized || condMo.length || def.pins.some((p) => p.dim) || (/^(M0|R180|M180)$/.test(it.rot) && def.mo?.some((m) => m.k === "text" && !m.text?.includes("%")))) && def.mo ? (
            <g transform={matrix(it.rot, it.x, it.y, scaleOf(it))} strokeLinecap="round" strokeLinejoin="round" style={{ "--s": Math.abs(scaleOf(it)[1]) } as React.CSSProperties}>
              {pairTexts([...(shapes ?? def.mo), ...condMo], def.isa).filter((m) => !m.off && !/%(%|\{|[A-Za-z_])/.test(m.text ?? "") && !(m.pin && hide?.has(m.pin))).flatMap((m, i) =>
                [...def.pins, ...(def.cond_pins ?? [])].some((p) => p.dim && p.name === m.pin)
                  ? instPins(it, def).filter((p) => p.el === m.pin).map((p) => <g key={`${i} ${p.name}`} transform={`translate(${p.x} ${p.y})${sized ? ` scale(${1 / kx} ${1 / ky})` : ""}`}>{moEl(m, i, it.rot, domOf(def, m), def.isa)}</g>)
                  : m.pin && sized ? ((q) => (q ? [<g key={i} transform={same(q.x, q.y)}>{moEl(m, i, it.rot, q.domain, def.isa)}</g>] : [moEl(m, i, it.rot, undefined, def.isa)]))(pinOf(def, m.pin))
                  : [moEl(m, i, it.rot, domOf(def, m), def.isa)])}
            </g>
          ) : def ? <use href={`#sym-${def.name}`} transform={matrix(it.rot, it.x, it.y, scaleOf(it))} style={{ "--s": Math.abs(scaleOf(it)[1]) } as React.CSSProperties} />
            : <rect x={it.x - 16} y={it.y - 16} width={32} height={32} strokeDasharray="4 3" />}
          {def?.mo?.length && ports ? <PortLabels it={it} def={def} hide={hide} /> : null}
          {def?.mo?.length ? <BoundInputs it={it} def={def} /> : null}
          {def?.mo?.length ? <MoNames it={it} def={def} /> : <>
            {def?.texts && <SymTexts def={def} it={it} />}
            {def && (def.pin_labels || def.pins.some((p) => p.just)) && <PinLabels it={it} def={def} />}
            <g stroke="none"><SymLabels it={it} def={def} /></g>
          </>}
        </g>
      );
    }
  }
});

const COLOR: Record<Shape["t"], string> = { wire: "var(--sch-wire)", conn: "var(--sch-wire)", flag: "var(--sch-label)", sym: "var(--sch-symbol)", text: "var(--sch-comment)", draw: "var(--sch-drawing)" };
/** The schematic as it would print: no grid, selection, hover or open-pin marks. */
function ExportSvg({ items, lib }: { items: Item[]; lib: Record<string, SymbolDef> }) {
  const left = leftLabels(items);
  const conn = connectivity(items, lib);
  const defs = [...new Set(items.flatMap((it) => (it.t === "sym" ? [defOf(lib, it)] : [])).filter((d): d is SymbolDef => !!d))];
  const at = connPins(items, lib), shapes = items.flatMap((it) => (it.t === "conn" ? [connShape(it, at)] : [])), still = designShapes(items, lib);
  return (
    <Printing.Provider value={true}>
    <svg xmlns="http://www.w3.org/2000/svg" style={inkVars(mainDomain(shapes.map((c) => c.domain)))}>
      <defs>{defs.map((d) => <SymbolGraphics key={d.name} def={d} />)}</defs>
      <g data-content="" fill="none" strokeLinecap="round">
        {items.map((it, i) => isShape(it) && (
          <g key={i} color={colorOf(it)} stroke="currentColor" strokeWidth={it.t === "wire" ? 2 : 1.6}>
            <ItemView it={it} lib={lib} leftward={it.t === "flag" && left.has(`${it.x},${it.y}`)} conn={it.t === "conn" ? connShape(it, at) : undefined} shapes={it.t === "sym" ? still.get(it.attrs.InstName ?? "") : undefined} />
          </g>
        ))}
        {conn.dots.map(([x, y, d]) => <circle key={`d${x},${y}`} cx={x} cy={y} r={4} fill={d ? domainStyle(d).color : "var(--sch-wire)"} />)}
      </g>
    </svg>
    </Printing.Provider>
  );
}

/** The schematic as an SVG file (asked where); nothing drawn: nothing. */
export const exportSchematic = () => ((s) => void (s.items.some(isShape) && saveSvg(schematicSvg(s.items, s.lib), "")))(useS.getState());

/** Standalone SVG of the whole schematic in the light theme, cropped to its content. */
export function schematicSvg(items: Item[], lib: Record<string, SymbolDef>): string {
  const host = document.createElement("div");
  host.style.cssText = "position:fixed;left:-100000px;top:0";
  document.body.append(host);
  const root = createRoot(host);
  try {
    flushSync(() => root.render(<ExportSvg items={items} lib={lib} />));
    const svg = host.querySelector("svg")!;
    // <use> → copies of the symbol graphics: not every program follows href into <defs>
    for (const use of [...svg.querySelectorAll("use")]) {
      const ref = svg.querySelector(`#${CSS.escape(use.getAttribute("href")!.slice(1))}`); // (a name with dots or a colon is no selector as it is)
      if (!ref) continue;
      const g = ref.cloneNode(true) as SVGGElement;
      g.removeAttribute("id");
      g.setAttribute("transform", use.getAttribute("transform") ?? "");
      g.setAttribute("style", use.getAttribute("style") ?? ""); // (its size --s: its lines' thickness, resolved below)
      use.replaceWith(g);
    }
    svg.querySelector("defs")?.remove();
    return withLightTheme(() => {
      inlineStyles(svg);
      // one <text> per line: macOS's own SVG renderer (Preview, Keynote) ignores tspan positions
      for (const t of [...svg.querySelectorAll("text")].filter((t) => t.querySelectorAll("tspan").length > 1)) {
        for (const span of t.querySelectorAll("tspan")) {
          const line = t.cloneNode(false) as SVGTextElement;
          line.setAttribute("y", span.getAttribute("y")!);
          line.textContent = span.textContent;
          t.before(line);
        }
        t.remove();
      }
      const b = svg.querySelector<SVGGElement>("g[data-content]")!.getBBox(), m = 16;
      svg.setAttribute("viewBox", `${b.x - m} ${b.y - m} ${b.width + 2 * m} ${b.height + 2 * m}`);
      svg.setAttribute("width", String(Math.ceil(b.width + 2 * m)));
      svg.setAttribute("height", String(Math.ceil(b.height + 2 * m)));
      svg.querySelector("g[data-content]")!.removeAttribute("data-content");
      return `<?xml version="1.0" encoding="UTF-8"?>\n${new XMLSerializer().serializeToString(svg)}\n`;
    });
  } finally {
    root.unmount();
    host.remove();
  }
}

/** The parts whose look their own parameters choose (`visible = DynamicSelect(…)`: a tank lying,
 *  a closed one's roof): their graphics as the design has them, by instance name. */
function designShapes(items: Item[], lib: Lib) {
  const out = new Map<string, MoShape[]>();
  for (const it of items) {
    const def = it.t === "sym" ? defOf(lib, it) : undefined;
    const s = it.t === "sym" && def && hasVisibility(def) ? dynamicShapes(it, def, {}) : undefined;
    if (s && it.t === "sym") out.set(it.attrs.InstName ?? "", s);
  }
  return out;
}

const NO_ITEMS: Item[] = [];
const colorOf = (it: Shape) => (it.t === "text" && it.directive ? "var(--sch-directive)" : COLOR[it.t]);

export const Schematic = memo(function Schematic() {
  const { items, lib, sel, tool, nets, sim, fitToken, stale, diff, symbolDoc, icon } = useS(
    useShallow((s) => ({ items: s.items, lib: s.lib, sel: s.sel, tool: s.tool, nets: currentNets(s), sim: s.sim, fitToken: s.fitToken, stale: s.stale, diff: s.diff, symbolDoc: isSymbolDoc(s.path) || s.view === "icon", icon: s.view === "icon" ? s.icon : null })),
  );
  const moFile = isModelicaDoc(useS((s) => s.path)), moDoc = moFile && !icon; // (a diagram: not while its icon is drawn)
  // (what its model inherits, `extends Base`: drawn greyed under its own parts, not to edit; its own
  // connections to them routed to their connectors)
  // (none in the operator picture: its own layout, hmi.rs's, without the diagram's greyed base)
  const inheritedAll = useS((s) => s.inherited), pictured = useS((s) => s.picture), inh = moDoc && !pictured ? inheritedAll : NO_ITEMS;
  const realtime = useS((s) => s.moMode === "realtime") && moDoc; // (a click on a component: its faceplate)
  const design = useS((s) => s.moMode === "design") && moDoc; // (its parts' connectors named)
  // (the operator picture: its parts and lines as the backend finds them (hmi.rs), asked anew as the
  // diagram changes; a part's data unclear, all shown: Problems says why)
  const pictureOn = useS((s) => s.picture) && moDoc;
  // (undefined: not answered yet (off, or asked anew for another document); null: its data unclear, or no plant
  // part in it (all shown, not a blank canvas); `asked`
  // the parts and connections it was asked for, by name and ends: one placed or pasted since is shown, and stays
  // selected, until it answers anew)
  const [picture, setPicture] = useState<{ asked: Set<string>; parts: Set<string>; lines: Set<string> } | null | undefined>(undefined);
  useEffect(() => {
    if (!pictureOn) return setPicture(undefined);
    // (an answer asked for before the picture was switched off or the diagram changed: not taken)
    let on = true;
    const t = window.setTimeout(() => {
      const s = useS.getState();
      void invoke<{ objects: { part: string }[]; lines: { ends: [string, string] }[] } | null>("mo_picture", { items: s.items, dir: s.path ? folderOf(s.path) : null, libraries: s.libraries })
        .then((p) => on && setPicture(p ? { asked: new Set(s.items.map(pictureKey)), parts: new Set(p.objects.map((o) => o.part)), lines: new Set(p.lines.map((l) => l.ends.join(" "))) } : null))
        .catch(() => on && setPicture(null));
    }, 300);
    return () => ((on = false), window.clearTimeout(t));
  }, [pictureOn, items]);
  // (switched off: all, though the last picture is still in this render's state)
  const inPicture = (it: Item) => !pictureOn || !picture || (it.t === "sym" ? picture.parts.has(it.attrs.InstName ?? "") : it.t === "conn" && picture.lines.has(`${it.a} ${it.b}`)) || (it.t === "sym" || it.t === "conn") && !picture.asked.has(pictureKey(it));
  // (what is not drawn is no target either: a click or a band selects no part hidden by the picture)
  const shownOnly = picture ? inPicture : undefined;
  pictureShows = shownOnly;
  // (the diagram gone, Simulate's plot or the text in its place: Select all takes all again)
  useEffect(() => () => void (pictureShows = undefined), []);
  // (what the picture hides no longer selected, however it was (Find, a problem shown): Delete, Rotate or a
  // drag would act on parts not drawn)
  useEffect(() => {
    if (!shownOnly) return;
    const { items, sel } = useS.getState();
    const kept = sel.filter((i) => items[i] && shownOnly(items[i]));
    if (kept.length < sel.length) useS.setState({ sel: kept });
  }, [picture, sel]); // eslint-disable-line react-hooks/exhaustive-deps
  // git comparison: items only in the old revision (removed) and only in the current one (added)
  const diffSets = useMemo(() => {
    if (!diff) return null;
    // canonical form: the backend fills defaults (text align, empty extra) and sorts attributes
    const k = (it: Item) => JSON.stringify(
      it.t === "text" ? { ...it, align: it.align || "Left 2" }
      // (a diagram's statement text is as loaded, not as saved since: no part of what it is)
      : it.t === "sym" ? { ...it, attrs: Object.fromEntries(Object.entries(it.attrs).sort(([a], [b]) => (a < b ? -1 : 1))), extra: moFile ? [] : it.extra ?? [] }
      : it.t === "conn" ? { ...it, extra: [] }
      : it.t === "flag" ? { ...it, extra: it.extra ?? [] } : it,
    );
    const now = new Set(items.map(k)), then = new Set(diff.items.map(k));
    return { removed: diff.items.filter((it) => !now.has(k(it))), added: new Set(items.flatMap((it, i) => (then.has(k(it)) ? [] : [i]))) };
  }, [diff, items, moFile]);
  const svgRef = useRef<SVGSVGElement>(null);
  const [view, setView] = useState<View>({ x: 120, y: 120, k: 1.5 });
  drawn = { items, lib, view };
  const [cursor, setCursor] = useState<Pt>([0, 0]);
  const [wireStart, setWireStart] = useState<Pt | null>(null);
  /** An icon's polygon being drawn: its points so far. */
  const [polyPts, setPolyPts] = useState<Pt[] | null>(null);
  const iconView = useS((s) => s.view === "icon");
  /** A Modelica connection being drawn: the connector it starts at, its points so far. */
  const [connDraw, setConnDraw] = useState<{ a: string; domain: string; pts: Pt[] } | null>(null);
  const [hFirst, setHFirst] = useState<boolean | null>(null);
  const [hover, setHover] = useState(-1);
  const [hoverPin, setHoverPin] = useState<number>(); // probing: the part's pin under the pointer
  const pastedAt = useRef({ t: 0, x: 0, y: 0 });
  const [preview, setPreview] = useState<Item[] | null>(null);
  const [boxSel, setBoxSel] = useState<[Pt, Pt] | null>(null);
  /** A differential probe being dragged: its red probe's wire/label, red at `a` (on the schematic),
   *  black at `b` (on screen) */
  const [diffProbe, setDiffProbe] = useState<{ from: number; a: Pt; b: Pt } | null>(null);
  const drag = useRef<Drag | null>(null);
  const mods = useRef(false);
  /** True while the view is the automatic fit; then layout changes refit instead of cropping. */
  const autoFit = useRef(true);
  const shown = preview ?? items;
  // (Real time: the parts' signal connectors that nothing connects or sets, left out)
  // (and in the design too, but for the part selected or under the pointer, and while a connection
  // is drawn: what can be connected is shown where it is wanted)
  const unwired = useMemo(() => unwiredPins(items, lib), [items, lib]);
  // (Real time: and the physical connectors' look, the circles of a fluid or heat port or a
  // measuring point: the lines meet the symbols; a signal's arrow stays, it says which way)
  const unshown = useMemo(() => {
    if (!realtime) return unwired;
    const out = new Map<string, Set<string>>();
    for (const it of items) {
      const def = it.t === "sym" ? defOf(lib, it) : undefined;
      if (it.t !== "sym" || !def?.mo?.some((m) => m.pin)) continue;
      const inst = it.attrs.InstName ?? "", own = [...(unwired.get(inst) ?? []), ...pinsOn(it, def).filter((p) => p.name && !p.dir).map((p) => p.name)];
      if (own.length) out.set(inst, new Set(own));
    }
    return out;
  }, [realtime, unwired, items, lib]);
  // (Simulate and Real time: the parts' dynamic graphics, their state at the run's time cursor, else
  // its latest: a valve's opening, a tank's level; their values asked for together a few times a
  // second while the run goes, once more at its end, and as the cursor moves)
  const animated = useS((s) => s.moMode !== "design") && moDoc;
  // (by their text: an edit, a drag that names the same do not ask anew)
  const refKey = useMemo(() => (animated ? dynamicRefs(items, lib).join("\n") : ""), [animated, items, lib]);
  const refs = useMemo(() => (refKey ? refKey.split("\n") : []), [refKey]);
  // (the run this diagram shows, and whether it goes: over or paused, asked as the cursor moves and for
  // each single step, not every 250 ms)
  // (Open instance: another window's run, the values inside one of its components, `prefix`)
  const run = useS(shownRun), going = useS(shownGoing), prefix = useS(shownPrefix);
  const still = useMemo(() => designShapes(items, lib), [items, lib]);
  // (what is wrong at which part: rumoca's check, fabelica's look at the diagram, a run's errors
  // and warnings (problems.tsx); a mark at each, red for an error, its messages on hover)
  const problems = useProblems(), proofMarks = useProofMarks();
  const marks = useMemo(() => {
    const out = new Map<string, { error: boolean; lines: string[] }>();
    if (!moDoc) return out;
    for (const p of problems) {
      if (!p.inst) continue;
      const m = out.get(p.inst) ?? { error: false, lines: [] };
      m.error ||= p.severity === "error";
      m.lines.push(`${p.severity === "error" ? "✗" : "⚠"} ${p.message}`);
      out.set(p.inst, m);
    }
    return out;
  }, [problems, moDoc]);
  const selSet = useMemo(() => new Set(sel), [sel]);
  const conn = useMemo(() => connectivity(inh.length ? [...shown, ...inh] : shown, lib), [shown, inh, lib]);
  // the select tool and the move tool (dragging parts off their wires) select alike
  const selecting = tool.k === "select" || tool.k === "move";
  // (a Modelica part selected in the design: resized by its corners)
  const sizing = ((it) => (!iconView && !realtime && selecting && sel.length === 1 && it?.t === "sym" && defOf(lib, it)?.mo?.length ? it : null))(shown[sel[0]]);
  const [, ended] = useState(0);
  const probing = probeMode(sim) && selecting && !moFile; // (a Modelica diagram's runs plot from the Variables panel)
  const defs = useMemo(() => Object.values(lib), [lib]);
  const connAt = useMemo(() => connPins(inh.length ? [...shown, ...inh] : shown, lib), [shown, inh, lib]);
  const itemsAt = useMemo(() => (shown === items ? connAt : connPins(items, lib)), [shown, items, lib, connAt]); // (hover: not anew every move)
  // (each connection's shape once per change: the same object while nothing moves, so its view is not drawn anew)
  const connShapes = useMemo(() => new Map(shown.flatMap((it) => (it.t === "conn" ? [[it, connShape(it, connAt)] as const] : []))), [shown, connAt]);
  // (an inherited connection whose connectors have no place, a class a tool wrote with no diagram: a line
  // between its two parts, to see what is connected with what)
  const inhAt = useMemo(() => new Map(inh.flatMap((it) => (it.t === "sym" ? [[it.attrs.InstName ?? "", [it.x, it.y] as [number, number]] as const] : []))), [inh]);
  const inhShapes = useMemo(() => new Map(inh.flatMap((it) => {
    if (it.t !== "conn") return [];
    const at = (end: string) => inhAt.get(end.split(".")[0].replace(/\[.*$/, "")); // (an array's element: the array's box)
    const sh = connShape(it, connAt), a = at(it.a), b = at(it.b);
    return [[it, !sh.pts.length && a && b ? { ...sh, pts: [a, b] } : sh] as const];
  })), [inh, connAt, inhAt]);
  const main = mainDomain([...connShapes.values()].map((c) => c.domain)), inkStyle = useMemo(() => inkVars(main), [main]);
  // (the operator picture's legend: its lines' kinds alone)
  const legendShapes = useMemo(() => (picture ? new Map([...connShapes].filter(([it]) => inPicture(it))) : connShapes), [picture, connShapes]); // eslint-disable-line react-hooks/exhaustive-deps
  // (the minimap: what is drawn)
  const mapped = useMemo(() => (shownOnly ? items.filter(shownOnly) : items), [items, picture, pictureOn]); // eslint-disable-line react-hooks/exhaustive-deps
  // (Simulate, Real time, a playback: what each connection shows of the run then, `lines.ts`: a Binary
  // signal's state, which way a fluid or heat flows, a heat line's temperature on the heat lines'
  // scale over the run; asked as the symbols' values are)
  // (by their text: a drag, an edit that names the same do not ask anew, nor scan the run's temperatures again)
  const lineKey = animated && run != null ? [...new Set([...connShapes].flatMap(([it, c]) => (it.t === "conn" ? lineRefs(c.domain, it.a, it.b) : [])))].join("\n") : "";
  const lineNames = useMemo(() => (lineKey ? lineKey.split("\n") : []), [lineKey]);
  const pickNames = useMemo(() => [...new Set([...refs, ...lineNames])], [refs, lineNames]);
  // (the symbols' and the lines' values: one question for both)
  const { v: live } = usePick(run, pickNames, going, prefix);
  // (what the MCU blocks' displays show, the parts' pictures over their screens: fabelica#16)
  const partKey = useMemo(() => (animated && run != null ? items.flatMap((it) => (it.t === "sym" && it.attrs.InstName ? [it.attrs.InstName] : [])).join("\n") : ""), [animated, run, items]);
  const partNames = useMemo(() => (partKey ? partKey.split("\n") : []), [partKey]);
  const { v: screens } = usePick<number[]>(run, partNames, going, prefix, "mo_displays");
  const moving = useMemo(() => {
    if (!animated || !(Object.keys(live).length || Object.keys(screens).length)) return null;
    const out = new Map<string, MoShape[]>();
    for (const it of items) {
      const def = it.t === "sym" ? defOf(lib, it) : undefined;
      const s = it.t === "sym" && def ? dynamicShapes(it, def, live) : undefined;
      const screen = it.t === "sym" ? screenShape(screens[it.attrs.InstName ?? ""], def?.mo) : null;
      if (it.t === "sym" && (s || (screen && def?.mo))) out.set(it.attrs.InstName ?? "", screen ? [...(s ?? def!.mo!), screen] : s!);
    }
    return out;
  }, [animated, live, screens, items, lib]);
  // (the heat lines' temperatures over the run, their colors' scale: once it is over or paused, every
  // few seconds while it goes; a scan of all it recorded, not with each value)
  const tempKey = lineKey ? [...new Set([...connShapes].flatMap(([it, c]) => (it.t === "conn" && c.domain === "heat" ? [`${it.a}.T`, `${it.b}.T`] : [])))].join("\n") : "";
  const temps = useMemo(() => (tempKey ? tempKey.split("\n") : []), [tempKey]);
  const [heatRange, setHeatRange] = useState<[number, number]>();
  const gathered = useRef({ of: "", after: null as number | null, lo: Infinity, hi: -Infinity });
  useEffect(() => {
    if (run == null || !temps.length) return setHeatRange(undefined);
    // (gathered: each question scans only what the run recorded since the last, by time, the lock it shares
    // with the run held briefly, one at a time; a paused run's single steps asked for too. Kept across a
    // pause, a going on, its end: the same run's and temperatures' not scanned again)
    // ponytail: the scale only grows, from the run's start: an endless run's dropped oldest samples stay in
    // it; a scale of what the record still holds, rescanned now and then, if a day's run needs one
    const g = gathered.current, of = `${run}|${temps.join("\n")}`;
    if (g.of !== of) Object.assign(g, { of, after: null, lo: Infinity, hi: -Infinity });
    let on = true, asking = false, again = false;
    const get = () => {
      if (asking) return void (again = true);
      asking = true;
      void invoke<[([number, number] | null)[], number | null]>("mo_range", { run, names: temps.map((n) => prefix + n), after: g.after }).then(([r, last]) => {
        if (!on || g.of !== of) return;
        for (const x of r) if (x) (g.lo = Math.min(g.lo, x[0])), (g.hi = Math.max(g.hi, x[1]));
        g.after = last;
        setHeatRange(g.lo <= g.hi ? [g.lo, g.hi] : undefined);
      }, () => {}).finally(() => ((asking = false), on && again && ((again = false), get())));
    };
    get();
    let t = useS.getState().mo?.t;
    const stepped = useS.subscribe(() => ((s) => !!s.mo?.paused && s.mo.t !== t && ((t = s.mo.t), get()))(useS.getState()));
    const every = going ? setInterval(get, 3000) : undefined;
    return () => ((on = false), stepped(), clearInterval(every));
  }, [run, temps, going, prefix]);
  // (a connector of more than one connection, a branch's: its flow is the branches' sum, not one line's)
  const shared = useMemo(() => {
    const n = new Map<string, number>();
    for (const it of connShapes.keys()) if (it.t === "conn") for (const e of [it.a, it.b]) n.set(e, (n.get(e) ?? 0) + 1);
    return (e: string) => (n.get(e) ?? 0) > 1;
  }, [connShapes]);
  // (a flow is none below a ten-thousandth of the largest of its kind on the diagram then: a stagnant pipe's numerical noise)
  const lineLook = useMemo(() => {
    const most = (q: string) => Math.max(0, ...lineNames.flatMap((n) => (n.endsWith(q) && live[n] !== undefined ? [Math.abs(live[n])] : [])));
    const scale = { fluid: most(".m_flow"), heat: most(".Q_flow") };
    return new Map([...connShapes].flatMap(([it, c]) => (it.t === "conn" ? [[it, lineLive(c.domain, it.a, it.b, (n) => live[n], heatRange, shared, scale)] as const] : [])));
  }, [connShapes, live, lineNames, heatRange, shared]);

  // net of the hovered item (for net highlight + status bar)
  const hoverNet = hover >= 0 && nets && items[hover]?.t !== "sym" ? nets.nets[hover]?.[0] ?? null : null;
  /** The pin of part `it` near `p` (probing: its own current, Ib(Q1)); none: the part's body. */
  const pinAt = (it: Item | undefined, p: Pt) => {
    if (it?.t !== "sym") return undefined;
    // (8 px on screen, but at most a grid step: zoomed out, the body stays the body)
    const tol = Math.min(GRID, Math.max(GRID * 0.5, 8 / view.k));
    let best: number | undefined, d0 = tol * tol;
    pins(it, defOf(lib, it)).forEach(([x, y], k) => {
      const d = (x - p[0]) ** 2 + (y - p[1]) ** 2;
      if (d <= d0) (best = k), (d0 = d);
    });
    return best;
  };
  // probing a part: the status bar names the current a click plots
  const hoverCurrent = probing && hover >= 0 && items[hover]?.t === "sym" && nets ? partCurrent(nets, hover, hoverPin) : "";
  useEffect(() => {
    useStatus.setState({ probe: hoverCurrent || null });
    return () => useStatus.setState({ probe: null });
  }, [hoverCurrent]);

  // the operating point (.op, fresh): node voltages by net, part currents by name (I(R1), a
  // source's v1#branch; a .step run's per step, `out [R=1k]`)
  const opNow = !!sim?.run?.plot.startsWith("op") && !stale;
  // (looked up by name, once per run: the overlay asks for every part on every render)
  const opByName = useMemo(() => {
    const m = new Map<string, [string, number, number, string][]>();
    for (const r of sim?.run?.op ?? []) {
      const k = r[0].replace(/ \[[^\]]*\]$/, "").toLowerCase();
      m.set(k, [...(m.get(k) ?? []), r]);
    }
    return m;
  }, [sim]);
  const opRows = (name: string) => opByName.get(name.toLowerCase()) ?? [];
  const opCurrent = (i: number, pin?: number) => {
    if (!nets) return null;
    const label = partCurrent(nets, i, pin), inst = nets.insts[i] ?? "";
    const rows = label ? opRows(label) : [];
    const got = rows.length ? rows : inst ? opRows(`${inst}#branch`) : [];
    return got.length ? `${label || `I(${inst})`} = ${got.map((r) => si(r[1], "A", 4)).join(" / ")}` : null;
  };
  /** A part's current, or its pins' where several are sensed (a transistor's Ic, Ib, Ie, a block's);
   *  nomospice's own op-amp's and gate's only on hover at its pins: written out they cover the
   *  drawing */
  const opCurrents = (i: number) => {
    const pins = nets?.pin_currents?.[i] ?? [];
    if (modelSub(sim?.netlist, i)) return []; // (as the run says, its includes read; a two-pin one too, the not gate)
    if (pins.filter(Boolean).length > 1) return pins.flatMap((label, k) => (label && opCurrent(i, k)) || []);
    const one = opCurrent(i);
    return one ? [one] : [];
  };
  /** Values written beside the net labels and the parts (the canvas menu's Show operating point) */
  const [opShown, setOpShown] = useState(false);

  const size = useSize(svgRef);

  /** `its` in the middle, at the zoom that fits them, at most `cap`; nothing to show: the origin. */
  const frame = (its: Item[], cap = FIT_MAX) => {
    const left = leftLabels(items);
    const b = union([...its.map((it) => box(it, lib, left)), ...(useS.getState().view === "icon" ? [[-440, -440, 440, 440] as Box] : [])]); // (an icon: its whole sheet and the connectors around it)
    const { w, h } = size;
    if (!b) return setView({ x: w / 2, y: h / 2, k: 1.5 });
    const pad = Math.min(FIT_PADDING, w / 8, h / 8); // a low canvas (plot + panel open) must not shrink the circuit to nothing
    const k = clampZoom(Math.min((w - 2 * pad) / Math.max(b[2] - b[0], 1), (h - 2 * pad) / Math.max(b[3] - b[1], 1), cap));
    setView({ k, x: w / 2 - ((b[0] + b[2]) / 2) * k, y: h / 2 - ((b[1] + b[3]) / 2) * k });
  };
  const fit = () => {
    autoFit.current = true;
    frame([...items.filter(inPicture), ...(picture ? [] : inh)]);
  };
  // refit on document load, and on layout changes (waveform pane opening) while still auto-fitted
  useEffect(fit, [fitToken, size.w === 0]);
  // (what the model inherits, answered after its own parts: fitted to them all while still auto-fitted)
  // (cleared too, another document's let go: fitted to its own parts again)
  useEffect(() => void (autoFit.current && fit()), [inh]); // eslint-disable-line react-hooks/exhaustive-deps
  // (the operator picture switched on or off, another document: fitted to it once it is answered (the last
  // one's dropped; its data unclear, to all), to all when off; not as it is edited)
  const refit = useRef(false);
  useEffect(() => void ((refit.current = true), setPicture(undefined)), [pictureOn, fitToken]);
  useEffect(() => {
    if (refit.current && (picture !== undefined || !pictureOn)) (refit.current = false), fit();
  }, [picture, pictureOn]); // eslint-disable-line react-hooks/exhaustive-deps
  const prevSize = useRef(size);
  useEffect(() => {
    const p = prevSize.current;
    prevSize.current = size;
    if (!p.w || !size.w) return;
    if (autoFit.current) fit();
    else setView((v) => ({ ...v, x: v.x + (size.w - p.w) / 2, y: v.y + (size.h - p.h) / 2 }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [size]);
  useEffect(() => {
    const onFit = () => fit();
    // (found items: in the middle; zoomed out as far as they need, in to at least 1:1 (a part
    // found while zoomed far out is no dot), never further than a fit)
    const onShow = (e: Event) => {
      const its = ((e as CustomEvent<number[]>).detail ?? []).map((i) => items[i]).filter(Boolean);
      if (!its.length || !size.w || !size.h) return;
      autoFit.current = false;
      frame(its, Math.max(view.k, 1)); // (zoomed in further already: kept, if they fit)
    };
    // (the menu's Zoom In / Out: as the corner's buttons)
    const onZoom = (e: Event) => zoomBy(ZOOM_STEP ** (e as CustomEvent<number>).detail);
    window.addEventListener("nomospice:fit", onFit);
    window.addEventListener("nomospice:show", onShow);
    window.addEventListener("nomospice:zoom", onZoom);
    return () => (window.removeEventListener("nomospice:fit", onFit), window.removeEventListener("nomospice:show", onShow), window.removeEventListener("nomospice:zoom", onZoom));
  });
  useLayoutEffect(() => {
    if (tool.k !== "wire") setWireStart(null), setConnDraw(null);
    // the snapped cursor is not tracked in select mode: start the ghost where the mouse is (before paint)
    const { x, y } = useStatus.getState();
    setCursor([x, y]);
  }, [tool.k]);
  useEffect(() => {
    let op = "";
    // stale results: auto net names (N001 ...) may now denote other nodes, so no value
    // (a .step run: the net's value per step, `out [R=1k]`, in order)
    const vs = hoverNet && opNow ? opRows(hoverNet) : [];
    if (vs.length) op = ` = ${vs.map((v) => v[1].toPrecision(5)).join(" / ")} V`;
    // a part: its current, as the operating point lists it
    const part = !hoverNet && opNow && hover >= 0 && items[hover]?.t === "sym" ? opCurrent(hover, hoverPin) : null;
    useStatus.setState({ net: hoverNet ? hoverNet + op : part, zoom: view.k });
  }, [hoverNet, view.k, sim, stale, hover, hoverPin, nets, items]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const cancel = () => (wireStart || connDraw || polyPts ? (setWireStart(null), setConnDraw(null), setPolyPts(null)) : useS.setState({ tool: { k: "select" } }));
    window.addEventListener("nomospice:cancel", cancel);
    return () => window.removeEventListener("nomospice:cancel", cancel);
  }, [wireStart, connDraw, polyPts]);

  const centerAt = useCallback(([x, y]: Pt) => {
    autoFit.current = false;
    setView((v) => ({ ...v, x: size.w / 2 - x * v.k, y: size.h / 2 - y * v.k }));
  }, [size]);

  const toWorld = (e: { clientX: number; clientY: number }): Pt => {
    const r = svgRef.current!.getBoundingClientRect();
    return [(e.clientX - r.left - view.x) / view.k, (e.clientY - r.top - view.y) / view.k];
  };
  /** Zoomed by factor `f` about the middle. */
  const zoomBy = (f: number) => zoomAt(view.k * f, size.w / 2, size.h / 2);
  const zoomAt = (k: number, sx: number, sy: number) => {
    autoFit.current = false;
    setView((v) => {
      const nk = clampZoom(k);
      const fx = (sx - v.x) / v.k, fy = (sy - v.y) / v.k;
      return { k: nk, x: sx - fx * nk, y: sy - fy * nk };
    });
  };

  const placed = (it: Item, [x, y]: Pt): Item => {
    const { items, lib } = useS.getState(); // (now's: one placed after its symbol loaded is named among them)
    if (it.t === "wire" || it.t === "raw") return it;
    if (it.t === "conn") return ((b) => (b ? shifted(it, x - snap(b[0]), y - snap(b[1])) : it))(box(it, lib));
    if (it.t === "draw") return ((b) => shifted(it, x - snap(b[0]), y - snap(b[1])))(box(it, lib)!); // (what is drawn at the cursor, as a paste, by whole grid steps: the core keeps integers)
    if (it.t === "sym" && !it.attrs.InstName && moDoc) {
      // (a Modelica component: named after its class, pump1, controlValve2)
      const last = it.sym.split(".").pop()!;
      // (a connector, the diagram's own signal: small beside the components)
      const def = defOf(lib, it), small: Record<string, string> = def?.pins.length === 1 && !def.pins[0].name ? { MoScale: "0.3 0.3" } : {};
      // (as its class asks to be placed: `inner Modelica.Fluid.System system`, the one name the
      // fluid parts' `outer … system` find; placeable() keeps it from being placed twice)
      const own: Record<string, string> | null = def?.default_name ? { InstName: def.default_name, ...(def.default_prefixes ? { Prefixes: def.default_prefixes } : {}) } : null;
      // (and with the modifiers its class gives a new one: an analog input `start = 0, min = 0, max = 100`)
      const mods: Record<string, string> = def?.default_modifiers ? { Modifiers: def.default_modifiers } : {};
      return { ...it, x, y, attrs: { ...(own ?? { InstName: nextInst(items, last[0].toLowerCase() + last.slice(1)) }), ...small, ...mods, ...it.attrs } };
    }
    if (it.t === "sym" && !it.attrs.InstName) {
      const def = defOf(lib, it);
      return { ...it, x, y, attrs: { InstName: nextInst(items, prefixOf(it, def) || "X"), ...it.attrs } };
    }
    return { ...it, x, y };
  };
  /** Pasted items at `at`: a part whose name is taken (or pasted twice) renumbered, as LTspice does
   *  (the preview shows the names the click gives). */
  const pasted = (its: Shape[]): Shape[] => {
    // (a Modelica diagram: the pasted parts' new names, by which their connections come along)
    const renamed = new Map<string, string>();
    const out: Shape[] = [], taken = new Set(items.flatMap((it) => (it.t === "sym" && it.attrs.InstName ? [it.attrs.InstName.toUpperCase()] : [])));
    // (an analysis pasted next to the schematic's own: an alternative, as "+" on the result tabs adds them)
    const runs = (it: Item) => it.t === "text" && it.directive && it.text.split("\n").some((l) => ANY_ANALYSIS.test(l.trim()));
    let active = items.some(runs); // (also once one pasted here stays active: the others become alternatives)
    for (const it of its) {
      let s = it;
      if (s.t === "text" && s.directive && active) {
        // its analysis lines that read as an alternative (the rule result tabs use): a comment of their
        // own below what stays active (a .param beside them); others stay as they are
        const lines = s.text.split("\n"), alt = new Set<number>();
        lines.forEach((l, i) => ANALYSIS.test(l.trim()) && analysisOptions([{ text: [i, ...continuation(lines, i)].map((j) => lines[j]).join("\n"), directive: false }]).length && [i, ...continuation(lines, i)].forEach((j) => alt.add(j)));
        if (alt.size) {
          const rest = lines.filter((_, j) => !alt.has(j));
          if (rest.some((l) => l.trim())) out.push({ ...s, text: rest.join("\n") });
          out.push({ ...s, y: s.y + (rest.some((l) => l.trim()) ? 32 * rest.length : 0), text: lines.filter((_, j) => alt.has(j)).join("\n"), directive: false });
          continue;
        }
      }
      if (runs(s)) active = true;
      if (s.t === "sym") {
        // (its symbol not loaded yet: the prefix its own name has, R1 -> R2, not U1)
        const before = s.attrs.InstName ?? "";
        const prefix = moDoc ? before.replace(/\d+$/, "") || ((n) => n[0].toLowerCase() + n.slice(1))(s.sym.split(".").pop()!) : prefixOf(s, defOf(lib, s)) || /^[a-z]/i.exec(s.attrs.InstName ?? "")?.[0].toUpperCase() || "X";
        // (numbered past the pasted parts' own names too: R1 R2 into a document with R1 -> R3 R2)
        if (!s.attrs.InstName || taken.has(s.attrs.InstName.toUpperCase())) s = { ...s, attrs: { ...s.attrs, InstName: nextInst([...items, ...its, ...out], prefix, !moDoc) } };
        taken.add(s.attrs.InstName.toUpperCase());
        // (a copy is a new statement of the file: not the one it was copied from; its prefixes kept,
        // `inner` of a World, which its declaration's text had)
        const pre = /^\s*((?:(?:inner|outer|replaceable|final|parameter|constant|input|output|flow|stream|discrete)\s+)+)/.exec(s.extra?.[0] ?? "")?.[1].trim();
        if (moDoc) renamed.set(before, s.attrs.InstName), (s = { ...s, attrs: pre && !s.attrs.Prefixes ? { ...s.attrs, Prefixes: pre } : s.attrs, extra: undefined });
      }
      out.push(s);
    }
    if (!moDoc) return out;
    // connections between pasted parts connect the copies; one to a part left behind stays behind
    const ref = (r: string) => ((i) => (renamed.has(i) ? renamed.get(i)! + r.slice(i.length) : null))(r.split(".")[0]);
    return out.flatMap((it): Shape[] => {
      if (it.t !== "conn") return [it];
      const a = ref(it.a), b = ref(it.b);
      return a && b ? [{ t: "conn", a, b, p: it.p }] : [];
    });
  };
  // named once per paste (not per mouse move): the preview follows the cursor by shifting these
  const pasteNamed = useMemo(() => (tool.k === "paste" ? pasted(tool.items) : []), [tool, items, lib]); // eslint-disable-line react-hooks/exhaustive-deps
  const wirePath = (a: Pt, b: Pt): Item[] => {
    // (a symbol's line: a drawing, straight at any angle)
    if (symbolDoc) return a[0] === b[0] && a[1] === b[1] ? [] : [{ t: "draw", kind: "LINE", width: "Normal", p: [a[0], a[1], b[0], b[1]] }];
    const corner: Pt = hFirst ?? true ? [b[0], a[1]] : [a[0], b[1]];
    return dropZeroWires([
      { t: "wire", x1: a[0], y1: a[1], x2: corner[0], y2: corner[1] },
      { t: "wire", x1: corner[0], y1: corner[1], x2: b[0], y2: b[1] },
    ]);
  };

  /** The corner between a connection's last point and `to`: along x first, then y. */
  const connCorner = (pts: Pt[], to: Pt): Pt => [to[0], pts[pts.length - 1][1]];

  const onPointerDown = (e: React.PointerEvent) => {
    window.getSelection()?.removeAllRanges(); // back on the canvas: ⌘A/Delete act on the schematic again
    // (a field typed into, the inspector's: taken now, for what it was for, before the selection changes)
    if (document.activeElement instanceof HTMLInputElement) document.activeElement.blur();
    const items = useS.getState().items; // (as that took it: a drag starts from them, not the ones drawn)
    mods.current = e.shiftKey || e.metaKey || e.ctrlKey || e.altKey;
    const p = toWorld(e), g: Pt = [snap(p[0]), snap(p[1])];
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    if (e.button === 1 || (e.button === 0 && e.altKey)) {
      autoFit.current = false;
      drag.current = { k: "pan", sx: e.clientX, sy: e.clientY, vx: view.x, vy: view.y, moved: true };
      return;
    }
    if (e.button !== 0) return;
    if (tool.k === "wire" && moDoc) {
      // a Modelica connection: from a connector, over the corners clicked, to a connector of its kind
      const pin = pinNear(items, lib, p, 14 / Math.min(view.k, 1.5));
      const say = (net: string) => useStatus.setState({ net });
      if (!connDraw) return pin ? setConnDraw({ a: pin.ref, domain: pin.domain, pts: [pin.p] }) : say("a connection starts at a connector");
      if (!pin) return setConnDraw({ ...connDraw, pts: [...connDraw.pts, connCorner(connDraw.pts, g), g].filter((q, k, o) => !k || q[0] !== o[k - 1][0] || q[1] !== o[k - 1][1]) });
      if (pin.ref === connDraw.a) return;
      if (pin.domain !== connDraw.domain) return say(`${connDraw.domain || "?"} does not connect to ${pin.domain || "?"}: connectors of one kind only`);
      // (from connector to connector, no corner clicked: right-angled, out of each along its way)
      const at = connPins(items, lib), from = at(connDraw.a), to = at(pin.ref);
      const pts = connDraw.pts.length === 1 && from && to ? squareLine(from, to)
        : [...connDraw.pts, connCorner(connDraw.pts, pin.p), pin.p].filter((q, k, o) => !k || q[0] !== o[k - 1][0] || q[1] !== o[k - 1][1]);
      commit([...items, { t: "conn", a: connDraw.a, b: pin.ref, p: pts.flat() }]);
      setConnDraw(null);
    } else if (tool.k === "wire") {
      if (!wireStart) return setWireStart(g), setHFirst(null);
      const ends = g[0] !== wireStart[0] || g[1] !== wireStart[1];
      // (a symbol's line ends on another's end or a pin: a closed outline is done)
      const at = (x: number, y: number) => x === g[0] && y === g[1];
      const done = ends && (symbolDoc ? items.some((it) => (it.t === "draw" && it.kind === "LINE" && (at(it.p[0], it.p[1]) || at(it.p[2], it.p[3]))) || (it.t === "flag" && at(it.x, it.y))) : conn.isConn(g));
      if (ends) commit([...items, ...wirePath(wireStart, g)]);
      setWireStart(done ? null : g);
      setHFirst(null);
    } else if (tool.k === "shape" && tool.kind === "POLYGON") {
      // (point by point; back on its first point, a double-click or right-click: done)
      const pts = polyPts ?? [];
      if (pts.length >= 3 && g[0] === pts[0][0] && g[1] === pts[0][1]) return finishPoly(pts);
      if (!pts.length || g[0] !== pts[pts.length - 1][0] || g[1] !== pts[pts.length - 1][1]) setPolyPts([...pts, g]);
    } else if (tool.k === "shape") {
      drag.current = { k: "shape", kind: tool.kind, start: g, end: g, base: items };
    } else if (tool.k === "place") {
      const it = placed(tool.item, g), why = placeable(items, it);
      if (why) return void (useS.setState({ tool: { k: "select" } }), message(why, { title: "fabelica" }));
      commit([...items, it]);
    } else if (tool.k === "paste") {
      const out = pasteNamed.map((it) => shifted(it, g[0], g[1])); // (here, selected)
      commit([...items, ...out], out.map((_, k) => items.length + k));
      useS.setState({ tool: { k: "select" } });
      pastedAt.current = { t: Date.now(), x: e.clientX, y: e.clientY };
    } else if (tool.k === "delete") {
      const i = hit(items, lib, p, 6 / view.k, true, shownOnly);
      if (i >= 0) commit(items.filter((_, j) => j !== i), []), setHover(-1);
    } else {
      const i = hit(items, lib, p, 6 / view.k, !probing, shownOnly); // (probing: a drawing is no target; its edge plots or pans)
      if (i >= 0) {
        let next = sel;
        if (e.shiftKey || e.metaKey || e.ctrlKey) next = selSet.has(i) ? sel.filter((j) => j !== i) : [...sel, i];
        else if (!selSet.has(i)) next = [i];
        useS.setState({ sel: next });
        // probing, a wire or label: a drag is LTspice's differential probe, a click its plain one
        // (wires move with the move tool, M; from ground: V(0,b)); it ends on a wire or
        // label only, even under a text or a part
        const it = items[i];
        if (probing && tool.k === "select" && !mods.current && isNet(it)) {
          drag.current = { k: "diff", from: i, to: i, at: p, base: items, sx: e.clientX, sy: e.clientY, far: 0, moved: false };
          return;
        }
        // the plan is built on the first move (a click or a probe never needs it); the move tool:
        // the selection alone, its wires left where they are
        let built: ReturnType<typeof dragPlan> | null = null;
        const chosen = new Set(next);
        // (a symbol's lines are no wires: what is moved moves alone)
        const plan = tool.k === "move"
          ? (dx: number, dy: number) => items.map((it, j) => (chosen.has(j) && isShape(it) ? shifted(it, dx, dy) : it))
          : (dx: number, dy: number) => (built ??= dragPlan(items, lib, chosen))(dx, dy);
        drag.current = { k: "move", start: g, plan, moved: false, index: i, at: [0, 0], base: items, pin: probing ? pinAt(items[i], p) : undefined };
      } else if (e.shiftKey) {
        drag.current = { k: "box", start: p, end: p };
      } else {
        drag.current = { k: "pan", sx: e.clientX, sy: e.clientY, vx: view.x, vy: view.y, moved: false };
      }
    }
  };

  const onPointerMove = (e: React.PointerEvent) => {
    const p = toWorld(e), g: Pt = [snap(p[0]), snap(p[1])];
    if (g[0] !== useStatus.getState().x || g[1] !== useStatus.getState().y) useStatus.setState({ x: g[0], y: g[1] });
    // the snapped cursor is state only while a ghost / wire preview follows it (select mode: no re-render)
    if (!selecting && (g[0] !== cursor[0] || g[1] !== cursor[1])) setCursor(g);
    if (wireStart && hFirst === null && (g[0] !== wireStart[0] || g[1] !== wireStart[1]))
      setHFirst(Math.abs(g[0] - wireStart[0]) >= Math.abs(g[1] - wireStart[1]));
    const d = drag.current;
    if (!d) {
      const h = tool.k === "place" || tool.k === "paste" || tool.k === "wire" ? -1 : hit(items, lib, p, 6 / view.k, !probing, shownOnly, itemsAt);
      setHover(h);
      return setHoverPin((probing || opNow) && h >= 0 ? pinAt(items[h], p) : undefined); // (.op: a pin's current in the status bar)
    }
    if (d.k === "pan") {
      if (Math.hypot(e.clientX - d.sx, e.clientY - d.sy) > 3) d.moved = true; // SwiftFlow minimumDistance: 3
      if (d.moved) autoFit.current = false, setView((v) => ({ ...v, x: d.vx + e.clientX - d.sx, y: d.vy + e.clientY - d.sy }));
    } else if (d.k === "move") {
      const dx = g[0] - d.start[0], dy = g[1] - d.start[1];
      if (dx || dy) d.moved = true;
      d.at = [dx, dy];
      if (d.moved) setPreview(d.plan(dx, dy));
    } else if (d.k === "diff") {
      // another tool or an edit meanwhile (⌘Z, Delete): the drag is over, its indices stale
      if (!probing || useS.getState().items !== d.base) return (drag.current = null), setHover(-1), clearDrag();
      d.far = Math.hypot(e.clientX - d.sx, e.clientY - d.sy);
      if (d.far > 3) d.moved = true; // (less: a click, if a shaky one)
      if (!d.moved) return;
      d.to = hit(items, lib, p, 6 / view.k, false, isNet);
      setHover(d.to);
      // (the black one on screen, where the hidden pointer is, a zoom meanwhile or not)
      setDiffProbe({ from: d.from, a: d.at, b: [p[0] * view.k + view.x, p[1] * view.k + view.y] });
    } else if (d.k === "vertex") {
      const it = d.base[d.index];
      if (it?.t !== "draw" || (g[0] === d.at[0] && g[1] === d.at[1])) return;
      d.at = g;
      d.moved = true;
      setPreview(d.base.map((x, k) => (k === d.index ? gripTo(it, d.j, g) : x)));
    } else if (d.k === "seg") {
      const it = d.base[d.index];
      if (it?.t !== "conn" || (g[0] === d.at[0] && g[1] === d.at[1])) return;
      d.at = g;
      d.moved = true;
      setPreview(d.base.map((x, k) => (k === d.index ? { ...it, p: moveSegment(d.pts, d.j, g).flat() } : x)));
    } else if (d.k === "size") {
      const it = d.base[d.index], f = Math.hypot(p[0] - d.c[0], p[1] - d.c[1]) / d.r0;
      const k = d.k0.map((v) => Math.min(20, Math.max(0.2, Math.round(v * f * 10) / 10))) as Pt;
      if (it?.t !== "sym" || (k[0] === d.now[0] && k[1] === d.now[1])) return;
      d.now = k;
      setPreview(d.base.map((x, j) => (j === d.index ? sized(it, k) : x)));
    } else if (d.k === "shape") {
      d.end = g;
      setPreview([...d.base, newGraphic(d.kind, [...d.start, ...g])]);
    } else (d.end = p), setBoxSel([d.start, p]);
  };

  /** An icon's polygon drawn point by point, done: placed (three points at least), selected. */
  const finishPoly = (pts: Pt[]) => {
    const items = useS.getState().items;
    setPolyPts(null);
    if (pts.length < 3) return;
    commit([...items, newGraphic("POLYGON", pts.flat())], [items.length]);
    useS.setState({ tool: { k: "select" } });
  };

  /** What a drag shows while it lasts, gone. */
  const clearDrag = () => {
    setPreview(null);
    setBoxSel(null);
    setDiffProbe(null);
  };

  /** The pointer taken away (a system gesture): the drag ends, nothing done. */
  const onPointerCancel = () => {
    if (drag.current?.k === "pan") ended((n) => n + 1);
    drag.current = null;
    setHover(-1);
    clearDrag();
  };

  const onPointerUp = () => {
    const d = drag.current;
    drag.current = null;
    if (d?.k === "pan") ended((n) => n + 1); // (the grabbing hand comes from the ref: a render puts it back)
    if (d?.k === "move") {
      // dragged back to the start: nothing changed; edited by keyboard meanwhile (⌃R, Delete, ⌘Z):
      // that edit wins, the drag (planned on the old items) is dropped
      if (d.moved && (d.at[0] || d.at[1]) && useS.getState().items === d.base) {
        // from the plan, not `preview` state: the last pointermove may not have rendered yet
        const next = dropZeroWiresKeepSel(d.plan(d.at[0], d.at[1]), sel);
        commit(next.items, next.sel);
      }
      // LTspice: a plain click probes at once; modifier clicks only change the selection
      else if (!d.moved && probing && !mods.current && useS.getState().items === d.base) probe(d.base[d.index], false, d.pin);
      // (Real time: a click on a component opens its faceplate over the diagram)
      else if (!d.moved && realtime && !mods.current && ((it) => it?.t === "sym" && it.attrs.InstName)(d.base[d.index])) openFaceplate((d.base[d.index] as Extract<Item, { t: "sym" }>).attrs.InstName!);
    } else if (d?.k === "diff") {
      // released on a wire or label: V(from,to) (on ground or its own net, a click: V(from)); on
      // nothing near the start: a shaky click
      const to = d.base[d.to] ?? (d.far <= 8 ? d.base[d.from] : undefined);
      if (to && probing && useS.getState().items === d.base) probe(d.base[d.from], false, undefined, to);
    } else if (d?.k === "vertex") {
      const it = d.base[d.index];
      if (d.moved && it?.t === "draw" && useS.getState().items === d.base) commit(d.base.map((x, k) => (k === d.index ? gripTo(it, d.j, d.at) : x)), [d.index]);
    } else if (d?.k === "seg") {
      const it = d.base[d.index];
      if (d.moved && it?.t === "conn" && useS.getState().items === d.base) commit(d.base.map((x, k) => (k === d.index ? { ...it, p: moveSegment(d.pts, d.j, d.at).flat() } : x)), [d.index]);
    } else if (d?.k === "size") {
      const it = d.base[d.index];
      if (it?.t === "sym" && (d.now[0] !== d.k0[0] || d.now[1] !== d.k0[1]) && useS.getState().items === d.base) commit(d.base.map((x, j) => (j === d.index ? sized(it, d.now) : x)), [d.index]);
    } else if (d?.k === "shape") {
      // (drawn: selected, its properties at hand; the tool done)
      if ((d.start[0] !== d.end[0] || d.start[1] !== d.end[1]) && useS.getState().items === d.base) {
        commit([...d.base, newGraphic(d.kind, [...d.start, ...d.end])], [d.base.length]);
        useS.setState({ tool: { k: "select" } });
      }
    } else if (d?.k === "pan" && !d.moved) useS.setState({ sel: [] });
    else if (d?.k === "box") {
      const [a, b] = [d.start, d.end]; // from the ref: the last pointermove may not have rendered
      const r: Box = [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])];
      // SwiftFlow selection mode "partial": anything the rectangle touches; shift adds to the selection,
      // and a shift-click that did not drag keeps it untouched
      if (r[2] - r[0] > 3 / view.k || r[3] - r[1] > 3 / view.k) {
        const left = leftLabels(items);
        // (a drawing only when wholly inside: a band around parts within a frame does not take the frame)
        const within = (q: Box) => q[0] >= r[0] && q[2] <= r[2] && q[1] >= r[1] && q[3] <= r[3];
        const at = connPins(items, lib);
        const hits = items.flatMap((it, i) => { const q = inPicture(it) && box(it, lib, left, at); return q && (it.t === "draw" ? within(q) : q[0] <= r[2] && q[2] >= r[0] && q[1] <= r[3] && q[3] >= r[1]) ? [i] : []; });
        useS.setState({ sel: [...new Set([...sel, ...hits])] });
      }
    }
    clearDrag();
  };

  const onContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    if (tool.k === "wire" && (wireStart || connDraw)) return setWireStart(null), setConnDraw(null);
    if (polyPts) return finishPoly(polyPts);
    if (!selecting) return useS.setState({ tool: { k: "select" } });
    const p = toWorld(e), g: Pt = [snap(p[0]), snap(p[1])];
    const i = hit(items, lib, p, 6 / view.k, !probing, shownOnly); // (as hover and click: no drawing while probing)
    // right-click acts on what is under the pointer: it joins/sets the selection first
    if (i >= 0 && !selSet.has(i)) useS.setState({ sel: [i] });
    openMenu(e.clientX, e.clientY, menuFor(i, g, i >= 0 && selSet.has(i) ? sel.length : 1));
  };

  const menuFor = (i: number, g: Pt, count: number): MenuItem[] => {
    const it = items[i];
    const set = useS.setState;
    const net = i >= 0 ? nets?.nets[i]?.[0] : undefined;
    const selectNet = () => set({ sel: items.flatMap((x, j) => (isNet(x) && nets?.nets[j]?.[0] === net ? [j] : [])) });
    const edit = () => set({ sel: [i], dialog: { k: "edit", index: i } });
    // a part: its current, and each pin's where it has its own (a transistor's Ib, a subcircuit's pins)
    const own = probing && it?.t === "sym" && nets ? partCurrent(nets, i) : "";
    const plot: MenuItem[] = !probing || !it ? [] : it.t !== "sym" ? (canProbe(it) ? [{ label: `Plot V(${net ?? "?"})`, run: () => probe(it) }] : [])
      : !nets ? (canProbe(it) ? [{ label: "Plot its current", run: () => probe(it) }] : []) // (no fresh netlist yet: the probe re-runs first)
      : [...(own ? [{ label: `Plot ${own}`, run: () => probe(it) }] : []),
        // (a big IC: its first pins; any pin by clicking near it)
        ...(nets?.pin_currents?.[i] ?? []).flatMap((c, k) => (c && c !== own ? [{ label: `Plot ${c}`, run: () => probe(it, false, k) }] : [])).slice(0, 8)];
    // two-pin parts: their power too (LTspice: alt-click)
    if (own && powerMode(sim) && it?.t === "sym" && nets?.nets[i]?.length === 2) plot.push({ label: `Plot power ${powerName(own)}`, run: () => probe(it, true) });
    const arrange: MenuItem[] = [
      { label: "Rotate", hint: "⌃R", run: () => transform(rotate) },
      { label: "Mirror", hint: "⌃E", run: () => transform(mirror) },
    ];
    const del: MenuItem = { label: count > 1 ? `Delete ${count} items` : "Delete", hint: "⌫", danger: true, run: deleteSelection };
    const clip: MenuItem[] = [{ label: "Copy", hint: "⌘C", run: () => copySelection() }, { label: "Cut", hint: "⌘X", run: () => copySelection(true) }];
    const back: MenuItem[] = useS.getState().parents.length ? [{ label: "Back to the schematic above", run: () => window.dispatchEvent(new Event("nomospice:up")) }] : [];
    const tidy: MenuItem[] = [
      { label: "Paste", hint: "⌘V", run: pasteClipboard },
      { label: "Select all", hint: "⌘A", run: () => set({ sel: items.flatMap((x, j) => (x.t === "raw" ? [] : [j])) }) },
      { label: "Fit view", hint: "Space", run: fit },
    ];
    // (an icon is drawn: lines, rectangles, ellipses; no pins or texts of a symbol file)
    if (!it && icon) return [{ label: "Line", hint: "W", run: () => set({ tool: { k: "wire" } }) }, "-", ...tidy];
    // (connections routed round the parts, `keep` says which; ⌘Z takes it back)
    const route = (keep: (x: Item) => boolean) => commit(autoRoute(items, lib, keep));
    const lines = items.some((x) => x.t === "conn");
    // (a Modelica diagram: its components and connections, no labels, texts or SPICE analyses)
    if (!it && moDoc) return [
      { label: "Tidy up and route", disabled: !lines, run: () => commit(autoRoute(autoPlace(items, lib), lib)) },
      { label: "Route all connections", disabled: !lines, run: () => route(() => true) },
      "-",
      { label: "Place component…", hint: "P", run: () => set({ dialog: { k: "parts" } }) },
      { label: "Connection", hint: "W", run: () => set({ tool: { k: "wire" } }) },
      "-",
      { label: "Run", hint: "⌘↵", run: simulate },
      { label: "Linear analysis…", run: () => set({ panel: "linear" }) },
      "-",
      ...tidy,
      { label: "Find…", hint: "⌘F", run: () => set({ dialog: { k: "find" } }) },
      "-",
      { label: "Export diagram as SVG…", disabled: !items.some(isShape), run: exportSchematic },
      ...back,
    ];
    if (!it && symbolDoc) return [
      { label: "Line", hint: "W", run: () => set({ tool: { k: "wire" } }) },
      { label: "Pin here…", hint: "N", run: () => newItem({ t: "flag", x: 0, y: 0, name: "" }, g) },
      { label: "Text here…", hint: "T", run: () => newItem({ t: "text", x: 0, y: 0, text: "", directive: false }, g) },
      "-",
      { label: "Symbol attributes…", run: () => set({ dialog: { k: "symattrs" } }) },
      "-",
      { label: "Paste", hint: "⌘V", run: pasteClipboard },
      { label: "Select all", hint: "⌘A", run: () => set({ sel: items.flatMap((x, j) => (x.t === "raw" ? [] : [j])) }) },
      { label: "Fit view", hint: "Space", run: fit },
      ...back,
    ];
    if (!it) return [
      { label: "Place component…", hint: "P", run: () => set({ dialog: { k: "parts" } }) },
      { label: "Wire", hint: "W", run: () => set({ tool: { k: "wire" } }) },
      { label: "Net label here…", hint: "N", run: () => newItem({ t: "flag", x: 0, y: 0, name: "" }, g) },
      { label: "Ground here", hint: "G", run: () => commit([...items, { t: "flag", x: g[0], y: g[1], name: "0" }]) },
      { label: "Comment here…", hint: "T", run: () => newItem({ t: "text", x: 0, y: 0, text: "", directive: false }, g) },
      { label: "SPICE directive here…", hint: "S", run: () => newItem({ t: "text", x: 0, y: 0, text: "", directive: true }, g) },
      "-",
      { label: "Edit simulation command…", run: () => set({ dialog: { k: "sim" } }) },
      { label: "Run", hint: "⌘↵", run: simulate },
      ...(opNow ? [{ label: opShown ? "Hide operating point" : "Show operating point", hint: "voltages at the labels, currents at the parts", run: () => setOpShown(!opShown) }] : []),
      "-",
      { label: "Paste", hint: "⌘V", run: pasteClipboard },
      { label: "Select all", hint: "⌘A", run: () => set({ sel: items.flatMap((x, j) => (x.t === "raw" ? [] : [j])) }) },
      { label: "Find…", hint: "⌘F", run: () => set({ dialog: { k: "find" } }) },
      { label: "Fit view", hint: "Space", run: fit },
      "-",
      { label: "Export schematic as SVG…", disabled: !items.some(isShape), run: exportSchematic },
      // (hierarchy: this schematic as a block of others in its folder; back to the one it was opened from)
      { label: "Create block symbol…", run: () => window.dispatchEvent(new Event("nomospice:block-symbol")) },
      { label: "New symbol", run: () => window.dispatchEvent(new Event("nomospice:new-symbol")) },
      ...back,
    ];
    // (a diagram's parts, the selected ones or the one clicked: made a model of their own)
    const subOf = moDoc && !realtime ? (i >= 0 && selSet.has(i) ? sel : i >= 0 ? [i] : []).flatMap((j) => ((x) => (x?.t === "sym" && x.attrs.InstName ? [x.attrs.InstName] : []))(items[j])) : [];
    // (a sequence's steps among them: a superstate of them too, #22)
    // (a step among them, by its connectors, as written or imported: its Active between its inPort and
    // its outPort; or a superstate, its abortPort)
    const has = (sym: string, n: string) => !!lib[symKey(sym)]?.pins.some((p) => p.name === n);
    const steps = subOf.length > 0 && items.some((x) => x.t === "sym" && subOf.includes(x.attrs.InstName ?? "") && (has(x.sym, "abortPort") || (has(x.sym, "Active") && has(x.sym, "inPort") && has(x.sym, "outPort"))));
    const sub: MenuItem[] = subOf.length ? [{ label: "Create subsystem…", run: () => set({ dialog: { k: "subsystem", insts: subOf } }) }, ...(steps ? [{ label: "Create superstate…", run: () => set({ dialog: { k: "subsystem", insts: subOf, superstate: true } }) }] : []), "-"] : [];
    if (count > 1) return [...sub, ...(symbolDoc ? [] : [...arrange, "-" as const]), ...clip, del]; // (a symbol's drawing is not rotated)
    switch (it.t) {
      case "sym": {
        const prefix = prefixOf(it, defOf(lib, it)); // the part's own Prefix wins, as in the netlist
        const kind = ({ D: "D", Q: "NPN|PNP", M: "NMOS|PMOS|VDMOS", J: "NJF|PJF", X: "SUBCKT" } as Record<string, string>)[prefix];
        // its schematic opens (to fix one the netlist refuses, too), unless it is this one (a test
        // bench of its part); a model is chosen for a part the netlist runs as no block
        const { sheet, file } = defOf(lib, it) ?? {}, here = sheet === useS.getState().path;
        const block = nets ? !!nets.sheets?.[i] : !!sheet && !here;
        // (a diagram's component: its class's model in a window of its own; in Real time its faceplate)
        const mo: MenuItem[] = !moDoc ? [] : [
          ...(realtime && it.attrs.InstName ? [{ label: "Faceplate", run: () => openFaceplate(it.attrs.InstName!) }] : []),
          // (Real time: the class's diagram with the run's values inside this component)
          realtime && it.attrs.InstName ? { label: "Open instance", run: () => void openInstance(it.attrs.InstName!, it.sym) } : { label: "Open class", run: () => void openClass(it.sym) },
        ];
        return [
          ...mo,
          { label: "Edit…", hint: probing ? undefined : "dbl-click", run: edit },
          ...(sheet && !here ? [{ label: "Open its schematic", run: () => window.dispatchEvent(new CustomEvent("nomospice:sheet", { detail: sheet })) }] : []),
          // (a symbol of the schematic's folder: drawn there, edited there)
          ...(file ? [{ label: "Edit its symbol", run: () => window.dispatchEvent(new CustomEvent("nomospice:sheet", { detail: file })) }] : []),
          ...(kind && !block ? [{ label: "Choose model from library…", run: () => set({ dialog: { k: "parts", replace: i, kind } }) }] : []),
          ...plot,
          "-", ...sub, ...arrange,
          { label: "Duplicate", hint: "⌘D", run: duplicate },
          "-", ...clip, del,
        ];
      }
      case "wire":
        return [...plot, { label: "Net label here…", run: () => newItem({ t: "flag", x: 0, y: 0, name: "" }, g) }, { label: "Select net", disabled: !net, run: selectNet }, "-", ...clip, del];
      case "flag":
        return [{ label: it.name === "0" && !symbolDoc ? "Ground" : "Rename…", disabled: it.name === "0" && !symbolDoc, run: edit }, ...plot, { label: "Select net", disabled: !net, run: selectNet }, "-", ...(it.name === "0" || symbolDoc ? [] : [{ label: "Make ground", run: () => commit(items.map((x) => (x === it ? { ...it, name: "0" } : x))) }]), ...clip, del];
      case "draw":
        return [{ label: "Duplicate", hint: "⌘D", run: duplicate }, "-", ...clip, del]; // (not rotated: parts only)
      case "conn": {
        // (a signal's: a linear analysis point on it)
        const point = (ap?: "in" | "out" | "loop") => commit(items.map((x) => (x === it ? (({ ap: _, ...rest }) => (ap ? { ...rest, ap } : rest))(it) : x)));
        const kinds: ["in" | "out" | "loop", string][] = [["in", "Input perturbation (u)"], ["out", "Output measurement (y)"], ["loop", "Loop transfer, opened here (L)"]];
        // (only a signal from an output to an input: a measuring line, a connector of no causality, is none)
        const dirOf = (end: string) => {
          const [inst, pin] = end.includes(".") ? [end.slice(0, end.indexOf(".")), end.slice(end.indexOf(".") + 1)] : [end, ""];
          const x = items.find((s) => s.t === "sym" && s.attrs.InstName === inst);
          if (x?.t !== "sym") return "";
          if (!pin) return ((s) => (!s ? "" : s.input ? "out" : "in"))(signalOf(x.sym)); // (the diagram's own connector: its input feeds, its output takes)
          return ((d) => (d ? pinsOn(x, d).find((p) => p.name === pin)?.dir : undefined))(defOf(lib, x)) ?? "";
        };
        const signal = [dirOf(it.a), dirOf(it.b)].sort().join() === "in,out";
        const lin: MenuItem[] = moDoc && signal && connShapes.get(it)?.domain === "real" ? [
          ...kinds.map(([k, label]): MenuItem => ({ label: `${it.ap === k ? "✓ " : ""}Analysis point: ${label}`, run: () => point(it.ap === k ? undefined : k) })),
          ...(it.ap ? [{ label: "Remove analysis point", run: () => point() }] : []),
          { label: "Linear analysis…", run: () => set({ panel: "linear" }) },
          "-",
        ] : [];
        // (the ones selected with it too)
        const these = new Set(selSet.has(i) ? sel.map((j) => items[j]) : [it]);
        const right: MenuItem = { label: these.size > 1 ? "Route these connections" : "Route", run: () => route((x) => these.has(x)) };
        return [...lin, right, "-", ...clip, del]; // (a copy of its own would be the same connection)
      }
      case "text":
        return [
          { label: "Edit…", run: edit },
          ...(symbolDoc ? [] : [{ label: it.directive ? "Turn into comment" : "Turn into SPICE directive", run: () => commit(items.map((x) => (x === it ? { ...it, directive: !it.directive } : x))) }]),
          "-", ...clip, del,
        ];
      default:
        return [];
    }
  };


  /** Open the edit dialog for the item under the pointer (wires have nothing to edit). */
  const editAt = (e: React.MouseEvent) => {
    const i = hit(items, lib, toWorld(e), 6 / view.k, true, shownOnly);
    // (a drawing: nothing to edit; a connector in the Icon view: edited in the diagram, only placed here)
    if (i >= 0 && items[i].t !== "wire" && items[i].t !== "draw" && !(icon && items[i].t === "sym")) useS.setState({ sel: [i], dialog: { k: "edit", index: i } });
  };

  /** Class (or symbol) `name` placed at `at` (the quick search's, a drop's), selected. */
  const insertAt = async (name: string, at: Pt) => {
    if (name === NEW_MCU) return placeMo(name); // (its dialog first: placed once it is made)
    const value = moDoc ? undefined : useS.getState().lib[symKey(name)]?.value;
    const item: Item = { t: "sym", sym: name, x: 0, y: 0, rot: "R0", attrs: value != null ? { Value: value } : {} };
    await loadSymbols([item]);
    if (moDoc) usedMo(name);
    const now = useS.getState().items, it = placed(item, at), why = placeable(now, it);
    if (why) return void message(why, { title: "fabelica" });
    commit([...now, it], [now.length]);
  };
  // the quick search: a double-click on an empty spot, a part found by
  // typing placed there
  const [quick, setQuick] = useState<{ sx: number; sy: number; at: Pt } | null>(null);
  const onDoubleClick = (e: React.MouseEvent) => {
    if (tool.k === "wire") return setWireStart(null), setConnDraw(null);
    if (tool.k === "shape") return polyPts && finishPoly(polyPts);
    // (the click that placed a paste, doubled — at its spot, within any double-click time: not an edit)
    const pa = pastedAt.current;
    if (Date.now() - pa.t < 2000 && Math.hypot(e.clientX - pa.x, e.clientY - pa.y) < 6) return;
    // while probing, clicks plot (LTspice); editing is right-click there
    if (!selecting || probing) return;
    const p = toWorld(e);
    if (!symbolDoc && !realtime && hit(items, lib, p, 6 / view.k, true, shownOnly) < 0) {
      const r = svgRef.current!.getBoundingClientRect();
      return setQuick({ sx: e.clientX - r.left, sy: e.clientY - r.top, at: [snap(p[0]), snap(p[1])] });
    }
    editAt(e);
  };
  // a class dragged from the library panel: placed where it is dropped
  const onDragOver = (e: React.DragEvent) => moDoc && !realtime && e.dataTransfer.types.includes(CLASS_DRAG) && (e.preventDefault(), (e.dataTransfer.dropEffect = "copy"));
  const onDrop = (e: React.DragEvent) => {
    const name = e.dataTransfer.getData(CLASS_DRAG);
    if (!name || !moDoc || realtime) return;
    e.preventDefault();
    const p = toWorld(e);
    void insertAt(name, [snap(p[0]), snap(p[1])]);
  };

  useEffect(() => {
    const el = svgRef.current!;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect();
      // OpenPCB camera: trackpad scroll pans, pinch (ctrl) and mouse wheel zoom to cursor
      const trackpad = !e.ctrlKey && e.deltaMode === 0 && (e.deltaX !== 0 || !Number.isInteger(e.deltaY) || Math.abs(e.deltaY) < 16);
      autoFit.current = false;
      if (trackpad) setView((v) => ({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY }));
      else setView((v) => {
        const nk = clampZoom(v.k * Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015) * (e.deltaMode === 1 ? 16 : 1)));
        const sx = e.clientX - r.left, sy = e.clientY - r.top;
        return { k: nk, x: sx - ((sx - v.x) / v.k) * nk, y: sy - ((sy - v.y) / v.k) * nk };
      });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  // labels whose wire leaves to the right are drawn to the left of their anchor
  const leftward = useMemo(() => leftLabels(shown), [shown]);
  const hoverIsSym = hover >= 0 && items[hover]?.t === "sym";
  const diffNet = diffProbe ? nets?.nets[diffProbe.from]?.[0] : undefined; // (highlighted with the hovered one)
  const hoverProbe = probing && hover >= 0 && canProbe(items[hover], hoverPin);
  const cursorStyle =
    tool.k === "delete" ? "not-allowed"
    : !selecting ? "crosshair"
    : drag.current?.k === "pan" ? "grabbing"
    : diffProbe ? "none" // (both probes are drawn)
    : hoverProbe ? (hoverIsSym ? PROBE_I : PROBE_V)
    : hover >= 0 ? (tool.k === "move" ? "move" : "pointer") : "default";
  const gap = GRID * view.k;
  const ghosts: Shape[] = tool.k === "paste" ? pasteNamed.map((it) => shifted(it, cursor[0], cursor[1])) : tool.k === "place" ? [placed(tool.item, cursor)].filter(isShape) : [];

  return (
    <div className="relative h-full w-full overflow-hidden bg-surface-schematic-canvas" style={inkStyle}>
      <svg
        ref={svgRef}
        className="h-full w-full select-none touch-none"
        style={{ cursor: cursorStyle }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerCancel}
        onPointerLeave={() => setHover(-1)}
        onContextMenu={onContextMenu}
        onDoubleClick={onDoubleClick}
        onDragOver={onDragOver}
        onDrop={onDrop}
      >
        <defs>
          {/* SwiftFlow Background "dots": hidden when spacing <= 2px */}
          <pattern id="grid" width={gap} height={gap} patternUnits="userSpaceOnUse" x={view.x % gap} y={view.y % gap}>
            <circle cx={0.75} cy={0.75} r={Math.min(1.2, 0.6 * view.k)} fill="var(--sch-grid)" opacity={Math.min(1, Math.max(0.3, view.k))} />
          </pattern>
          {defs.map((d) => <SymbolGraphics key={d.name} def={d} />)}
        </defs>
        {gap > 4 && <rect width="100%" height="100%" fill="url(#grid)" />}
        <g data-world transform={`translate(${view.x} ${view.y}) scale(${view.k})`} fill="none" strokeLinecap="round" style={{ "--k": view.k } as React.CSSProperties}>
          {icon && (
            <g pointerEvents="none">
              {/* the icon's sheet (±100), what the editor leaves as written (its connectors: parts, below) */}
              <rect x={-400} y={-400} width={800} height={800} fill="none" stroke="var(--text-tertiary)" strokeWidth={1} strokeDasharray="4 4" vectorEffect="non-scaling-stroke" />
              <g color="var(--sch-symbol)" strokeLinecap="round" strokeLinejoin="round">{icon.bg.map((m, k) => (m.k === "text" ? <text key={k} x={(m.p[0] + m.p[2]) / 2} y={(m.p[1] + m.p[3]) / 2} textAnchor="middle" dominantBaseline="central" fill="var(--sch-label)" stroke="none" fontSize={40}>{m.text}</text> : moEl(m, k)))}</g>
            </g>
          )}
          {inh.map((it, j) => isShape(it) && (
            <g key={`inh${j}`} color={colorOf(it)} stroke="currentColor" strokeWidth={it.t === "conn" ? 2 : 1.6} opacity={0.5} pointerEvents="none" className="[&_*]:[vector-effect:non-scaling-stroke]">
              <ItemView it={it} lib={lib} conn={it.t === "conn" ? inhShapes.get(it) : undefined} />
            </g>
          ))}
          {shown.map((it, i) => {
            if (!isShape(it)) return null;
            // (Real time: the process alone; Modelica.Fluid's `system`, its settings, not drawn)
            if (realtime && it.t === "sym" && it.sym === "Modelica.Fluid.System") return null;
            if (!inPicture(it)) return null;
            const selected = selSet.has(i);
            const net = it.t === "wire" ? nets?.nets[i]?.[0] : undefined;
            const netHi = probing && !!net && (net === hoverNet || net === diffNet);
            return (
              <g
                key={i}
                // (a symbol's drawing and pins: as a part's are)
                color={selected ? "var(--selection)" : diffSets?.added.has(i) ? "var(--series-3)" : symbolDoc && (it.t === "draw" || it.t === "flag") ? "var(--sch-symbol)" : colorOf(it)}
                stroke="currentColor"
                strokeWidth={it.t === "wire" ? (netHi ? 4 : 2) : 1.6}
                style={{ vectorEffect: "non-scaling-stroke", opacity: i === hover && !selected ? 0.75 : 1 }}
                className="[&_*]:[vector-effect:non-scaling-stroke]"
              >
                <ItemView it={it} lib={lib} leftward={it.t === "flag" && leftward.has(`${it.x},${it.y}`)} conn={it.t === "conn" ? connShapes.get(it) : undefined} {...(it.t === "conn" && lineLook.get(it))} sel={selected}
                  hide={it.t === "sym" && (realtime || !(selected || hover === i || connDraw || tool.k === "wire")) ? unshown.get(it.attrs.InstName ?? "") : undefined} shapes={it.t === "sym" ? moving?.get(it.attrs.InstName ?? "") ?? still.get(it.attrs.InstName ?? "") : undefined} ports={design} />
              </g>
            );
          })}
          {diffSets?.removed.map((it, j) => isShape(it) && (
            <g key={`rm${j}`} color="var(--series-8)" stroke="currentColor" strokeWidth={1.6} strokeDasharray="5 4" opacity={0.75} className="[&_*]:[vector-effect:non-scaling-stroke]">
              <ItemView it={it} lib={lib} />
            </g>
          ))}
          {/* (a symbol's origin: where it is placed) */}
          {!picture && conn.dots.map(([x, y, d]) => <circle key={`d${x},${y}`} cx={x} cy={y} r={4} fill={d ? domainStyle(d).color : "var(--sch-wire)"} />)}
          {marks.size > 0 && items.map((it, i) => {
            const m = it.t === "sym" ? marks.get(it.attrs.InstName ?? "") : undefined;
            if (!m || it.t !== "sym" || !inPicture(it)) return null;
            const [, y0, x1] = symBox(it, defOf(lib, it));
            return (
              <g key={`mark${i}`} aria-label={`Problem: ${it.attrs.InstName}`} style={{ cursor: "help" }}>
                <title>{m.lines.join("\n")}</title>
                {/* (the same size on screen at any zoom) */}
                <circle cx={x1} cy={y0} r={9 / view.k} fill={m.error ? "var(--danger, #dc2626)" : "var(--status-warning)"} stroke="var(--sch-paper)" strokeWidth={2 / view.k} />
                <text x={x1} y={y0} textAnchor="middle" dominantBaseline="central" fill="#fff" stroke="none" style={{ fontSize: 13 / view.k, fontWeight: 700 }}>!</text>
              </g>
            );
          })}
          {/* (a proof's verdicts, the Requirements tab's: at its bottom left, grey once the diagram changed) */}
          {moDoc && proofMarks.size > 0 && items.map((it, i) => {
            const m = it.t === "sym" ? proofMarks.get(it.attrs.InstName ?? "") : undefined;
            if (!m || it.t !== "sym" || !inPicture(it)) return null;
            const [x0, , , y1] = symBox(it, defOf(lib, it)), [glyph, color] = BADGE[m.verdict];
            return (
              <g key={`proof${i}`} aria-label={`Proof: ${it.attrs.InstName} ${m.verdict}`} style={{ cursor: "help" }}>
                <title>{[...m.lines, ...(m.stale ? ["(the diagram changed since the proof)"] : [])].join("\n")}</title>
                <rect x={x0 - 9 / view.k} y={y1 - 8 / view.k} width={18 / view.k} height={16 / view.k} rx={4 / view.k} fill={m.stale ? "var(--text-tertiary)" : color} stroke="var(--sch-paper)" strokeWidth={1.5 / view.k} />
                <text x={x0} y={y1} textAnchor="middle" dominantBaseline="central" fill="#fff" stroke="none" style={{ fontSize: 12 / view.k, fontWeight: 700 }}>{glyph}</text>
              </g>
            );
          })}
          {/* (parameters to estimate from data: ≈ at its top left, which they are on hover) */}
          {moDoc && items.map((it, i) => {
            if (it.t !== "sym" || !it.attrs.Estimate || !inPicture(it)) return null;
            const [x0, y0] = symBox(it, defOf(lib, it));
            return (
              <g key={`est${i}`} aria-label={`Parameters to estimate: ${it.attrs.InstName}`} style={{ cursor: "help" }}>
                <title>{`estimated from measured data: ${it.attrs.Estimate}`}</title>
                <rect x={x0 - 9 / view.k} y={y0 - 8 / view.k} width={18 / view.k} height={16 / view.k} rx={4 / view.k} fill="var(--selection)" stroke="var(--sch-paper)" strokeWidth={1.5 / view.k} />
                <text x={x0} y={y0} textAnchor="middle" dominantBaseline="central" fill="#fff" stroke="none" style={{ fontSize: 13 / view.k, fontWeight: 700 }}>≈</text>
              </g>
            );
          })}
          {symbolDoc && <path d="M-12 0H12M0 -12V12" stroke="var(--text-tertiary)" strokeWidth={1} vectorEffect="non-scaling-stroke" />}
          {/* (open connectors: a hint for drawing, not for a running diagram) */}
          {!realtime && !picture && conn.open.map(([x, y]) => <rect key={`o${x},${y}`} x={x - 3} y={y - 3} width={6} height={6} stroke="var(--sch-pin)" strokeWidth={1} vectorEffect="non-scaling-stroke" />)}
          {!!ghosts.length && (
            <g color="var(--selection)" stroke="currentColor" strokeWidth={1.6} opacity={0.7} className="[&_*]:[vector-effect:non-scaling-stroke]">
              {ghosts.map((it, k) => <ItemView key={k} it={it} lib={lib} />)}
            </g>
          )}
          {connDraw && (
            <polyline points={[...connDraw.pts, connCorner(connDraw.pts, cursor), cursor].map((q) => q.join(",")).join(" ")} fill="none"
              stroke={domainStyle(connDraw.domain).color} strokeWidth={domainStyle(connDraw.domain).width} strokeDasharray="8 6" opacity={0.8} vectorEffect="non-scaling-stroke" />
          )}
          {polyPts && (
            <polyline points={[...polyPts, cursor].map((q) => q.join(",")).join(" ")} fill="none" stroke="var(--selection)" strokeWidth={1.6} strokeDasharray="8 6" vectorEffect="non-scaling-stroke" />
          )}
          {/* (an icon graphic selected: its points to drag) */}
          {iconView && selecting && sel.length === 1 && shown[sel[0]]?.t === "draw" && grips(shown[sel[0]] as Drawing).map(([x, y], j) => (
            <rect key={`grip${j}`} role="button" aria-label={`Point ${j + 1}`} x={x - 4 / view.k} y={y - 4 / view.k} width={8 / view.k} height={8 / view.k} fill="var(--surface-panel)" stroke="var(--selection)" strokeWidth={1.5} vectorEffect="non-scaling-stroke" style={{ cursor: "move" }}
              onPointerDown={(e) => {
                if (e.button !== 0) return;
                e.stopPropagation();
                (e.currentTarget as Element).setPointerCapture(e.pointerId);
                drag.current = { k: "vertex", index: sel[0], j, base: useS.getState().items, moved: false, at: [x, y] };
              }} />
          ))}
          {/* (a connection selected: its level and upright segments to drag across their way) */}
          {!iconView && moDoc && selecting && sel.length === 1 && shown[sel[0]]?.t === "conn" && ((ps) => ps.slice(1).map((b, j) => {
            const a = ps[j], level = a[1] === b[1];
            if (level === (a[0] === b[0])) return null; // (slanted, or none long)
            const [x, y] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
            return (
              <rect key={`seg${j}`} role="button" aria-label={`Segment ${j + 1}: drag ${level ? "up or down" : "sideways"}`} x={x - 4 / view.k} y={y - 4 / view.k} width={8 / view.k} height={8 / view.k}
                fill="var(--surface-panel)" stroke="var(--selection)" strokeWidth={1.5} vectorEffect="non-scaling-stroke" style={{ cursor: level ? "ns-resize" : "ew-resize" }}
                onPointerDown={(e) => {
                  if (e.button !== 0) return;
                  e.stopPropagation();
                  (e.currentTarget as Element).setPointerCapture(e.pointerId);
                  drag.current = { k: "seg", index: sel[0], j, pts: ps, base: useS.getState().items, moved: false, at: [x, y] };
                }} />
            );
          }))(connShapes.get(shown[sel[0]] as Extract<Item, { t: "conn" }>)?.pts ?? [])}
          {sizing && ((it) => {
            const [x0, y0, x1, y1] = symBox(it, defOf(lib, it));
            return ([[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as Pt[]).map(([x, y], j) => (
              <rect key={`size${j}`} role="button" aria-label={`Resize ${it.attrs.InstName ?? ""}`} x={x - 4 / view.k} y={y - 4 / view.k} width={8 / view.k} height={8 / view.k} fill="var(--surface-panel)" stroke="var(--selection)" strokeWidth={1.5} vectorEffect="non-scaling-stroke"
                style={{ cursor: j % 2 ? "nesw-resize" : "nwse-resize" }}
                onPointerDown={(e) => {
                  if (e.button !== 0) return;
                  e.stopPropagation();
                  (e.currentTarget as Element).setPointerCapture(e.pointerId);
                  const k0 = scaleOf(it);
                  drag.current = { k: "size", index: sel[0], base: useS.getState().items, c: [it.x, it.y], r0: Math.max(1, Math.hypot(x - it.x, y - it.y)), k0, now: k0 };
                }} />
            ));
          })(sizing)}
          {wireStart && (
            <g stroke="var(--selection)" strokeWidth={2} strokeDasharray="8 6" opacity={0.8} className="[&_*]:[vector-effect:non-scaling-stroke]">
              {wirePath(wireStart, cursor).map((w, i) => (w.t === "wire" ? <line key={i} x1={w.x1} y1={w.y1} x2={w.x2} y2={w.y2} /> : w.t === "draw" && <line key={i} x1={w.p[0]} y1={w.p[1]} x2={w.p[2]} y2={w.p[3]} />))}
            </g>
          )}
          {!selecting && (
            <circle cx={cursor[0]} cy={cursor[1]} r={3} fill="none" stroke="var(--selection)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
          )}
          {opShown && opNow && nets && (
            <g className="fill-[var(--selection)] text-[11px]" stroke="none">
              {items.map((it, i) => {
                if (it.t === "flag" && !/^(0|gnd)$/i.test(it.name)) {
                  // (beside the label's box, on the side away from its wire)
                  const v = opRows(nets.nets[i]?.[0] ?? ""), left = leftward.has(`${it.x},${it.y}`), r = labelRect(it, left);
                  return v.length ? <text key={`op${i}`} x={left ? r[0] - 4 : r[2] + 4} y={it.y} dominantBaseline="middle" textAnchor={left ? "end" : "start"}>{v.map((x) => si(x[1], "V", 4)).join(" / ")}</text> : null;
                }
                if (it.t !== "sym") return null;
                const cs = opCurrents(i);
                const bb = symBox(it, defOf(lib, it));
                // (several: one a line, from the part's top)
                return cs.length ? (
                  <text key={`op${i}`} x={bb[2] + 4} y={cs.length > 1 ? bb[1] + 10 : bb[3]}>
                    {cs.map((c, k) => <tspan key={k} x={bb[2] + 4} dy={k ? "1.2em" : 0}>{c}</tspan>)}
                  </text>
                ) : null;
              })}
            </g>
          )}
          {boxSel && (
            <rect
              x={Math.min(boxSel[0][0], boxSel[1][0])} y={Math.min(boxSel[0][1], boxSel[1][1])}
              width={Math.abs(boxSel[1][0] - boxSel[0][0])} height={Math.abs(boxSel[1][1] - boxSel[0][1])}
              fill="var(--selection-soft)" stroke="var(--selection)" strokeWidth={1} vectorEffect="non-scaling-stroke"
            />
          )}
        </g>
        {/* (the black one in the text's colour: light on a dark canvas) */}
        {diffProbe && ([[[view.x + diffProbe.a[0] * view.k, view.y + diffProbe.a[1] * view.k], "#e0573a"], [diffProbe.b, "var(--text-strong)"]] as const).map(([q, c]) => (
          <g key={c} pointerEvents="none" color={c} transform={`translate(${q[0] - 1} ${q[1] - 23})`} dangerouslySetInnerHTML={{ __html: probeGlyph("currentColor") }} />
        ))}
      </svg>
      {stale && sim && (
        <div className="pointer-events-none absolute top-2 left-1/2 -translate-x-1/2 rounded-float border border-status-warning-border bg-status-warning-soft px-2 py-0.5 text-2xs text-status-warning">
          Schematic changed since last run
        </div>
      )}
      <Controls view={view} onZoom={zoomBy} onReset={() => zoomAt(1, size.w / 2, size.h / 2)} onFit={fit} />
      <Legend shapes={legendShapes} live={lineLook} heat={heatRange} />
      <MiniMap items={mapped} lib={lib} view={view} size={size} onCenter={centerAt} />
      {quick && <QuickInsert x={quick.sx} y={quick.sy} w={size.w} h={size.h} mo={moDoc} onPick={(n) => (setQuick(null), void insertAt(n, quick.at))} onClose={() => setQuick(null)} />}
    </div>
  );
});

/** What a class dragged from the library panel carries (its full name). */
/** Why `it` is not to be placed among `items` (none: it is): a class placed as `inner` under its
 *  default name (the Fluid System) once only, the outer declarations of the parts refer to that one. */
function placeable(items: Item[], it: Item): string | null {
  if (it.t !== "sym" || !/\binner\b/.test(it.attrs.Prefixes ?? "")) return null;
  const name = it.attrs.InstName;
  return items.some((x) => x.t === "sym" && x.attrs.InstName === name)
    ? `This diagram has its ${name} already: the parts that use it refer to the one inner ${name}, and a second one would be none of theirs.`
    : null;
}

export const CLASS_DRAG = "application/x-fabelica-class";

/** SPICE parts the quick search offers before anything is typed. */
const COMMON = ["res", "cap", "ind", "voltage", "current", "diode", "npn", "nmos", "opamp2"];

/** The quick search at (`x`, `y`) of the canvas (`w` × `h`): typed words find a Modelica class (or
 *  a SPICE symbol), best first, those placed last before anything is typed; Enter or a click places
 *  it; Esc or a click elsewhere closes it. */
const NO_CLASSES: MoClass[] = [];

function QuickInsert({ x, y, w, h, mo, onPick, onClose }: { x: number; y: number; w: number; h: number; mo: boolean; onPick: (name: string) => void; onClose: () => void }) {
  const [q, setQ] = useState(""), [i, setI] = useState(0);
  const classes = useMoClasses(""), lib = useS((s) => s.lib);
  const symbols = useMemo<MoClass[]>(() => (mo ? NO_CLASSES : Object.values(lib).filter((d) => !d.mo && !d.name.startsWith("subckt:")).map((d) => [d.name, d.desc || (d.sheet ? "block" : ""), "symbol"])), [mo, lib]);
  const recent = useMemo(() => (mo ? recentMo() : COMMON), [mo]);
  // (up to 40, nine in sight: those whose name starts with what is typed first, then those that have it
  // inside, a ControlValve after the Valves; the list scrolls)
  const hits = useMemo(() => rankClasses(q, mo ? classes : symbols, recent, 40), [q, mo, classes, symbols, recent]);
  const at = Math.min(i, Math.max(0, hits.length - 1));
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => void list.current?.children[at]?.scrollIntoView({ block: "nearest" }), [at]);
  // (the icons of what is shown: loaded as placing loads them. All of them at once: the answer is the
  // library's whole set, so asking for the missing ones alone would drop the others, which asked
  // for again would drop these: icons blinking. A class the answer has no icon for is not asked again.)
  const iconless = useRef(new Set<string>());
  useEffect(() => {
    if (!mo) return;
    const need = hits.filter((c) => !lib[symKey(c[0])] && !iconless.current.has(c[0]));
    if (!need.length) return;
    const t = setTimeout(() => void loadSymbols(hits.map((c) => ({ t: "sym", sym: c[0], x: 0, y: 0, rot: "R0", attrs: {} })))
      .then(() => need.forEach((c) => !useS.getState().lib[symKey(c[0])] && iconless.current.add(c[0]))).catch(() => {}), 80);
    return () => clearTimeout(t);
  }, [hits, mo, lib]);
  const [W, H] = [352, 52 + 9 * 40];
  return (
    <div role="dialog" aria-label="Quick insert" onPointerDown={(e) => e.stopPropagation()} onDoubleClick={(e) => e.stopPropagation()} onWheel={(e) => e.stopPropagation()}
      style={{ left: Math.max(8, Math.min(x - 16, w - W - 8)), top: Math.max(8, Math.min(y - 16, h - H - 8)), width: W }}
      className="absolute z-30 overflow-hidden rounded-float border border-border bg-surface-panel shadow-float">
      <input
        autoFocus aria-label={mo ? "Find a component" : "Find a part"} placeholder={mo ? "Find a component…  (e.g. valve, pump, PID)" : "Find a part…  (e.g. res, npn)"} value={q} spellCheck={false}
        onChange={(e) => (setQ(e.target.value), setI(0))} onBlur={onClose}
        onKeyDown={(e) => {
          e.stopPropagation(); // (the canvas's keys: not while typing here)
          if (e.key === "Escape") onClose();
          else if (e.key === "ArrowDown") e.preventDefault(), setI(Math.min(at + 1, hits.length - 1));
          else if (e.key === "ArrowUp") e.preventDefault(), setI(Math.max(at - 1, 0));
          else if (e.key === "Enter" && hits[at]) e.preventDefault(), onPick(hits[at][0]);
        }}
        className="h-10 w-full border-b border-border bg-transparent px-3 text-sm text-text outline-none placeholder:text-text-tertiary"
      />
      <ul ref={list} role="listbox" aria-label="Components found" className="max-h-[368px] overflow-y-auto py-1">
        {hits.map((c, k) => {
          const own = c[0].split(".").pop()!, pkg = c[0].slice(0, Math.max(0, c[0].length - own.length - 1)), def = lib[symKey(c[0])];
          return (
            <li key={c[0]} role="option" aria-selected={k === at} title={`${c[0]}${c[1] ? `: ${c[1]}` : ""}`}
              onMouseDown={(e) => (e.preventDefault(), onPick(c[0]))} onMouseEnter={() => setI(k)}
              className={cn("flex h-10 cursor-pointer items-center gap-2.5 px-3", k === at ? "bg-menu-highlight text-text-strong" : "text-text")}>
              <span className="grid h-7 w-7 shrink-0 place-items-center">{def ? <ClassIcon def={def} labels={false} className="h-7 w-7" /> : null}</span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-xs font-medium">{own}</span>
                <span className="block truncate text-2xs text-text-tertiary">{pkg || c[1]}</span>
              </span>
            </li>
          );
        })}
        {!hits.length && <li className="px-3 py-2 text-xs text-text-tertiary">{q ? "Nothing found." : "Type to find a component."}</li>}
      </ul>
      <div className="border-t border-border px-3 py-1.5 text-2xs text-text-tertiary">↑↓ choose · ↵ place here · Esc close</div>
    </div>
  );
}

/** A flow's way along a line: a chevron at the middle of each segment long enough for one. */
function FlowMarks({ pts, dir, color, w }: { pts: Pt[]; dir: number; color: string; w: number }) {
  const s = 2.5 * w;
  return (
    <g fill="none" stroke={color} strokeWidth={w} strokeLinecap="round" strokeLinejoin="round">
      {pts.slice(1).map((b, j) => {
        const a = pts[j];
        if (Math.hypot(b[0] - a[0], b[1] - a[1]) < 6 * s) return null;
        const deg = (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI + (dir < 0 ? 180 : 0);
        return <path key={j} d={`M${-s} ${-s}L0 0L${-s} ${s}`} transform={`translate(${(a[0] + b[0]) / 2} ${(a[1] + b[1]) / 2}) rotate(${deg})`} />;
      })}
    </g>
  );
}

/** The domains of a Modelica diagram's connections, as they are drawn (none: none); a running
 *  diagram's line looks. */
function Legend({ shapes, live, heat }: { shapes: Map<Item, ReturnType<typeof connShape>>; live: Map<Item, LineLive>; heat?: [number, number] }) {
  const gradient = useId(); // (its own: another diagram's legend has one too)
  const used = new Set([...shapes.values()].map((c) => c.domain || "other"));
  const shown = Object.entries(DOMAINS).filter(([k]) => used.has(k));
  if (!shown.length) return null;
  // (a running diagram's: what its lines' looks say)
  const looks = [...live.values()], on = looks.some((l) => l.on !== undefined), flow = looks.some((l) => l.flow !== undefined), hot = looks.some((l) => l.heat !== undefined) && heat;
  const degC = (k: number) => `${+(k - 273.15).toFixed(1)} °C`;
  return (
    <div aria-label="Connector legend" className="pointer-events-none absolute top-3 left-3 flex flex-col gap-1 rounded-float border border-border bg-surface-panel/90 px-2.5 py-2 text-2xs text-text-secondary shadow-float backdrop-blur">
      {shown.map(([k, d]) => (
        <div key={k} className="flex items-center gap-2">
          <svg width="24" height="8" aria-hidden="true"><path d="M2 4H22" stroke={domainStyle(k).color} strokeWidth={d.width} strokeDasharray={d.dash} strokeLinecap="round" /></svg>
          {d.label}
        </div>
      ))}
      {on && (
        <div className="flex items-center gap-2">
          <svg width="24" height="8" aria-hidden="true"><path d="M2 4H22" stroke={ON_COLOR} strokeWidth={3} strokeLinecap="round" /></svg>
          true
        </div>
      )}
      {flow && (
        <div className="flex items-center gap-2">
          <svg width="24" height="8" aria-hidden="true"><path d="M2 4H22M10 1L13 4L10 7" stroke="currentColor" strokeWidth={1.5} fill="none" strokeLinecap="round" /></svg>
          flow, faint: none
        </div>
      )}
      {hot && (
        <div className="flex items-center gap-2">
          <svg width="24" height="8" aria-hidden="true"><defs><linearGradient id={gradient}><stop offset="0" stopColor={heatColor(0)} /><stop offset="1" stopColor={heatColor(1)} /></linearGradient></defs><rect x="2" y="2" width="20" height="4" rx="2" fill={`url(#${gradient})`} /></svg>
          {degC(hot[0])} … {degC(hot[1])}
        </div>
      )}
    </div>
  );
}

/** SwiftFlow Controls: + / zoom% / − / fit, bottom-left, 12px margin. */
function Controls({ view, onZoom, onReset, onFit }: { view: View; onZoom: (f: number) => void; onReset: () => void; onFit: () => void }) {
  const btn = "flex h-6 w-8 items-center justify-center text-text-secondary hover:bg-surface-hover hover:text-text-strong [&_svg]:h-3.5 [&_svg]:w-3.5";
  return (
    <div role="group" aria-label="Graph controls" className="absolute bottom-3 left-3 flex flex-col divide-y divide-border rounded-float border border-border bg-surface-panel/90 shadow-float backdrop-blur">
      <button className={btn} aria-label="Zoom in" title="Zoom in" onClick={() => onZoom(ZOOM_STEP)}><Plus /></button>
      <button className={cn(btn, "font-mono text-2xs")} title="Reset to 100%" onClick={onReset}>{Math.round(view.k * 100)}%</button>
      <button className={btn} aria-label="Zoom out" title="Zoom out" onClick={() => onZoom(1 / ZOOM_STEP)}><Minus /></button>
      <button className={btn} aria-label="Fit view" title="Fit view (Space)" onClick={onFit}><Maximize /></button>
    </div>
  );
}

/** SwiftFlow MiniMap: 150×100, bottom-right; maps items ∪ viewport; click/drag recentres. */
const MiniMap = memo(function MiniMap({ items, lib, view, size, onCenter }: { items: Item[]; lib: Lib; view: View; size: { w: number; h: number }; onCenter: (p: Pt) => void }) {
  const ref = useRef<SVGSVGElement>(null);
  const vis: Box = [-view.x / view.k, -view.y / view.k, (size.w - view.x) / view.k, (size.h - view.y) / view.k];
  const boxes = useMemo(() => { const left = leftLabels(items); return items.map((it) => box(it, lib, left)); }, [items, lib]);
  const all = union([...boxes, vis])!;
  const pad = Math.max(all[2] - all[0], all[3] - all[1]) * 0.05;
  const vb = [all[0] - pad, all[1] - pad, all[2] - all[0] + 2 * pad, all[3] - all[1] + 2 * pad];
  const center = (e: React.PointerEvent) => {
    if (!(e.buttons & 1)) return;
    const m = ref.current!.getScreenCTM()!.inverse();
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m);
    onCenter([p.x, p.y]);
  };
  if (!items.some(isShape)) return null;
  return (
    <svg
      ref={ref}
      aria-label="Graph minimap"
      viewBox={vb.join(" ")}
      className="absolute right-3 bottom-3 h-[100px] w-[150px] cursor-pointer rounded-float border border-border bg-surface-panel/90 shadow-float"
      onPointerDown={(e) => { (e.target as Element).setPointerCapture(e.pointerId); center(e); }}
      onPointerMove={center}
    >
      {items.map((it, i) => {
        if (it.t === "wire") return <line key={i} x1={it.x1} y1={it.y1} x2={it.x2} y2={it.y2} stroke="var(--sch-wire)" strokeOpacity={0.5} strokeWidth={1} vectorEffect="non-scaling-stroke" />;
        if (it.t === "conn") return <polyline key={i} points={pts(it.p)} fill="none" stroke="var(--sch-wire)" strokeOpacity={0.5} strokeWidth={1} vectorEffect="non-scaling-stroke" />;
        if (it.t === "draw") return <g key={i} stroke="var(--sch-drawing)" strokeOpacity={0.5} strokeWidth={1} fill="none">{drawEl(it)}</g>; // (a frame: an outline, not a block over the circuit)
        const b = boxes[i];
        return b && <rect key={i} x={b[0]} y={b[1]} width={Math.max(b[2] - b[0], 4)} height={Math.max(b[3] - b[1], 3)} rx={1} fill="var(--text-tertiary)" fillOpacity={0.5} />;
      })}
      <path
        fillRule="evenodd" fill="var(--text-strong)" fillOpacity={0.06}
        d={`M${vb[0]} ${vb[1]}h${vb[2]}v${vb[3]}h${-vb[2]}Z M${vis[0]} ${vis[1]}H${vis[2]}V${vis[3]}H${vis[0]}Z`}
      />
      <rect x={vis[0]} y={vis[1]} width={vis[2] - vis[0]} height={vis[3] - vis[1]} fill="none" stroke="var(--selection)" strokeOpacity={0.6} strokeWidth={1.5} rx={2} vectorEffect="non-scaling-stroke" />
    </svg>
  );
});
