// A loop plan (fabelica#43) as the Loop plan tab and its CSV have it.

export type Loop = {
  id: string; level: string; from: string | null; to: string | null;
  designation: { function: string; product: string; location: string };
  card: number; channel: number; terminals: string[];
  cable: { type: string; length: number; cross_section: number; cores: string[] };
  check: { ok: boolean; says: string; resistance: number; needed: number; card_voltage: number; max_current: number };
  provenance: Record<string, string>; findings: string[];
};

/** The plan as a table to paste (CSV, one loop a row): a terminal and cable list for the electrician. */
export function planCsv(loops: Loop[]): string {
  const q = (s: string | number | null) => (s == null ? "" : /[",;\n]/.test(String(s)) ? `"${String(s).replace(/"/g, '""')}"` : String(s));
  const head = ["loop", "function", "product", "location", "from", "to", "card", "channel", "terminal +", "terminal -", "cable", "length m", "core +", "core -", "drives 20.5 mA", "findings"];
  const rows = loops.map((l) => [l.id, l.designation.function, l.designation.product, l.designation.location, l.from, l.to, l.card, l.channel, l.terminals[0], l.terminals[1], l.cable.type, l.cable.length, l.cable.cores[0], l.cable.cores[1], l.check.ok ? "yes" : l.check.says, l.findings.join(" | ")]);
  return [head, ...rows].map((r) => r.map(q).join(",")).join("\n") + "\n";
}
