// A loop plan (fabelica#43) as the Loop plan tab and its CSV have it.

export type Loop = {
  id: string; level: string; from: string | null; to: string | null;
  designation: { function: string; product: string; location: string };
  card: number; channel: number; terminals: string[];
  cable: { type: string; length: number; cross_section: number; cores: string[] };
  check: { ok: boolean; says: string; resistance: number; needed: number; card_voltage: number; max_current: number };
  provenance: Record<string, string>; findings: string[];
  /** the first terminal's number; the rules' values; the hand values, each with the rule's value it was set over */
  terminal: number;
  derived: Record<Field, string | number>;
  hand: Partial<Record<Field, Hand>>;
};

/** What can be set by hand: a loop's card.channel, its first terminal, its cable type. */
export type Field = "channel" | "terminal" | "cable";
export type Hand = { value: string | number; base: string | number; conflict: boolean };
/** The hand values kept for a diagram (fabelica.json's `loop_plan`, under its file name): by loop, by field. */
export type Kept = Record<string, Partial<Record<Field, { value: string | number; base: string | number }>>>;

/** `kept` with `field` of loop `id` set to `value` over the rule's `base` (the rule's own value: none
 *  kept); `null`: none kept. A loop with nothing kept goes. */
export function keep(kept: Kept, id: string, field: Field, value: string | number | null, base: string | number): Kept {
  const loop = { ...kept[id] };
  if (value === null || value === base) delete loop[field];
  else loop[field] = { value, base };
  const out = { ...kept };
  if (Object.keys(loop).length) out[id] = loop;
  else delete out[id];
  return out;
}

/** The plan as a table to paste (CSV, one loop a row): a terminal and cable list for the electrician. */
export function planCsv(loops: Loop[]): string {
  const q = (s: string | number | null) => (s == null ? "" : /[",;\n]/.test(String(s)) ? `"${String(s).replace(/"/g, '""')}"` : String(s));
  const head = ["loop", "function", "product", "location", "from", "to", "card", "channel", "terminal +", "terminal -", "cable", "length m", "core +", "core -", "drives 20.5 mA", "findings"];
  const rows = loops.map((l) => [l.id, l.designation.function, l.designation.product, l.designation.location, l.from, l.to, l.card, l.channel, l.terminals[0], l.terminals[1], l.cable.type, l.cable.length, l.cable.cores[0], l.cable.cores[1], l.check.ok ? "yes" : l.check.says, l.findings.join(" | ")]);
  return [head, ...rows].map((r) => r.map(q).join(",")).join("\n") + "\n";
}
