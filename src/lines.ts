// What a running diagram's connections show of the run at the time shown (Simulate, Real time, a
// playback): a Binary signal's state, which way a fluid's or heat's flow goes along a line, a heat
// line's temperature. Read by Schematic.tsx from the run's values of the names `lineRefs` gives.

/** A connection's look of the run: its flow along its points (1: from its end `a` to `b`, -1: back,
 *  0: none), a Boolean true, a temperature's place 0..1 in the heat lines' range over the run. */
export type LineLive = { flow?: -1 | 0 | 1; on?: boolean; heat?: number };

/** A flow is none below this share of the largest of its kind on the diagram then (`scale`), and
 *  below `FLOOR` (kg/s, W) in any case: a stagnant pipe's numerical noise, not a direction (a plant
 *  standing still has nothing larger to be measured against).
 *  ponytail: a model of flows below the floor (a gas sampling line's 1e-7 kg/s) shows none; a floor of
 *  its own, from the run's tolerance or a setting, if one is wanted */
const STILL = 1e-4, FLOOR = { fluid: 1e-6, heat: 1e-3 };

/** The run's names a connection's look reads, by its domain: a fluid line its ends' `m_flow`, a heat
 *  line its ends' `Q_flow` and its temperature `T`, a Binary signal its ends' value. A connector
 *  of the diagram's own (`push`) is a name itself. */
export function lineRefs(domain: string, a: string, b: string): string[] {
  if (domain === "fluid") return [`${a}.m_flow`, `${b}.m_flow`];
  if (domain === "heat") return [`${a}.Q_flow`, `${b}.Q_flow`, `${a}.T`, `${b}.T`];
  if (domain === "bool") return [a, b];
  return [];
}

/** A connection's look from the run's values (`val`: of a name, none where the run has none). A flow
 *  into a connector is positive (Modelica's): along the line from a to b where it enters b, or leaves
 *  a (one of the model's own the other way: into the model); read at an end of this one connection only (`shared`: one of more, a branch's, whose flow is
 *  all its lines' sum), none where both are shared. `heat`: the heat lines' range of temperatures
 *  over the run, [lo, hi]. */
export function lineLive(domain: string, a: string, b: string, val: (n: string) => number | undefined, heat?: [number, number], shared: (end: string) => boolean = () => false, scale: { fluid: number; heat: number } = { fluid: 0, heat: 0 }): LineLive {
  const first = (...ns: string[]) => ns.map(val).find((v) => v !== undefined && Number.isFinite(v));
  if (domain === "bool") {
    const v = first(a, b);
    return v === undefined ? {} : { on: v > 0.5 };
  }
  if (domain !== "fluid" && domain !== "heat") return {};
  // (a connector of the model's own, `port_a`, counts its flow the other way: into the model, from it along the line)
  const flowAt = (e: string) => ((v) => (v === undefined || !Number.isFinite(v) ? undefined : own(e) ? -v : v))(shared(e) ? undefined : val(`${e}.${q}`));
  const q = domain === "fluid" ? "m_flow" : "Q_flow", into = flowAt(b), out = flowAt(a);
  const f = into ?? (out === undefined ? undefined : -out);
  const live: LineLive = f === undefined ? {} : { flow: Math.abs(f) <= Math.max(FLOOR[domain], STILL * scale[domain]) ? 0 : f > 0 ? 1 : -1 };
  const t = domain === "heat" ? first(`${a}.T`, `${b}.T`) : undefined;
  if (t !== undefined && heat && heat[1] - heat[0] > 0.1) live.heat = Math.min(1, Math.max(0, (t - heat[0]) / (heat[1] - heat[0])));
  return live;
}

/** A connector of the model's own, `port_a`, `ports[2]`: no component's (`pipes[2].port_a` is one's). */
const own = (e: string) => !e.replace(/\[[^\]]*\]/g, "").includes(".");

/** A temperature's color, cold blue to hot red, `h` 0..1. */
export const heatColor = (h: number) => `hsl(${Math.round(220 * (1 - h))} 75% 45%)`;
/** A true Binary signal's color: the ISA-101 palette's good_green, its dark value in the dark (#24). */
export const ON_COLOR = "var(--isa-good-green, #2e9e4f)";
