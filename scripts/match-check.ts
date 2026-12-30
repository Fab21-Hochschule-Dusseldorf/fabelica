// Self-check of the command palette's matching (src/lib/match.ts): every word must be in the label, a
// word's start scores more than its middle: node scripts/match-check.ts (pnpm check runs it)
import assert from "node:assert/strict";
import { score } from "../src/lib/match.ts";
assert.equal(score("Export Code as Structured Text", "structured"), 2);
assert.equal(score("Panel: Requirements", "req"), 2);
assert.equal(score("Panel: Requirements", "requirements panel"), 5);
assert.equal(score("Settings: C compiler", "compiler zig"), null);
assert.equal(score("Save", "sa"), 3);
assert.equal(score("Usage", "sa"), 1);
console.log("match-check: ok");
