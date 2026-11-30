/** How the connections of each Modelica domain (a connector's, modelica.rs) are drawn, and their
 *  legend entries. */
// ponytail: defaults only; a project's settings will override them (ARCHITECTURE.md)
export const DOMAINS: Record<string, { label: string; color: string; width: number; dash?: string }> = {
  elec: { label: "Electrical", color: "#8a5a2b", width: 2 },
  fluid: { label: "Fluid", color: "#a87b00", width: 3 },
  real: { label: "Analog signal", color: "#2563eb", width: 2 },
  bool: { label: "Binary signal", color: "#7c3aed", width: 2, dash: "5 4" },
  int: { label: "Integer signal", color: "#0e7490", width: 2, dash: "1 3" },
  heat: { label: "Heat", color: "#dc2626", width: 3 },
  mech: { label: "Mechanical", color: "#15803d", width: 2 },
  other: { label: "Other", color: "#6e7781", width: 2 },
};

// (each color through --dom-<domain>: a sheet's main domain is drawn in the symbols' ink, see inkVars)
const STYLE = Object.fromEntries(Object.entries(DOMAINS).map(([k, s]) => [k, { ...s, color: `var(--dom-${k}, ${s.color})` }]));
export const domainStyle = (d: string) => STYLE[d] ?? STYLE.other;
/** The domain of a Modelica icon's color, if it is one's (a pipe's line of the Fabelica library: fluid). */
export const domainOfColor = new Map(Object.entries(DOMAINS).map(([k, s]) => [s.color, k]));

/** A sheet's main domain: the physical one (not a signal's) most of its connections are of, as a
 *  P&ID's process lines are drawn black or white, its signals in color; none: none. */
export function mainDomain(domains: Iterable<string>) {
  const n = new Map<string, number>();
  for (const d of domains) if (!/^(real|bool|int)$/.test(d)) ((k) => n.set(k, (n.get(k) ?? 0) + 1))(DOMAINS[d] ? d : "other");
  return [...n].sort((a, b) => b[1] - a[1])[0]?.[0];
}
/** Its connections', connectors' and legend's color, set where they are drawn: the symbols' ink. */
export const inkVars = (main?: string) => (main ? { [`--dom-${main}`]: "var(--sch-symbol)" } : {}) as React.CSSProperties;
