// Self-check of the loop plan's CSV (src/lib/loopPlan.ts): a field with a comma, a quote or a newline
// quoted, a quote doubled: node scripts/loopplan-check.ts (pnpm check runs it)
import assert from "node:assert/strict";
import { planCsv, type Loop } from "../src/lib/loopPlan.ts";
const loop: Loop = {
  id: "fv101", level: "Loop", from: "lic101.y", to: "v101.Position",
  designation: { function: "=v101", product: "-AO1.1", location: "+CAB1" }, card: 1, channel: 1, terminals: ["X1:1", "X1:2"],
  cable: { type: '2 × 1.5 mm², "shielded"', length: 2000, cross_section: 1.5, cores: ["white (+)", "brown (−)"] },
  check: { ok: false, says: "caps the current at 20.06 mA, the valve opens fully", resistance: 1046.7, needed: 21.46, card_voltage: 21, max_current: 20.06 },
  provenance: {}, findings: ["one", "two"],
};
const lines = planCsv([loop]).trimEnd().split("\n");
assert.equal(lines.length, 2);
assert.ok(lines[0].startsWith("loop,function,product,location,from,to,card,channel"));
assert.ok(lines[1].startsWith("fv101,=v101,-AO1.1,+CAB1,lic101.y,v101.Position,1,1,X1:1,X1:2,"), lines[1]);
assert.ok(lines[1].includes(',"2 × 1.5 mm², ""shielded""",2000,'), lines[1]);
assert.ok(lines[1].includes('"caps the current at 20.06 mA, the valve opens fully",one | two'), lines[1]);
console.log("loopplan-check: ok");
