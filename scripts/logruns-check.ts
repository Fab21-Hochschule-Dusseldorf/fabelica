// Self-check of the Log's folding (src/lib/logRuns.ts): three or more warnings of one code in a row are
// one run, two are not: node scripts/logruns-check.ts (pnpm check runs it)
import assert from "node:assert/strict";
import { logRuns } from "../src/lib/logRuns.ts";
const log = ["rumoca: M", "warning[WD001]: a", "warning[WD001]: b", "warning[WD001]: c", "warning[WF001]: d", "warning[WF001]: e", "done"];
assert.deepEqual(logRuns(log), [[0, 1], [1, 3], [4, 1], [5, 1], [6, 1]]);
assert.deepEqual(logRuns([]), []);
assert.deepEqual(logRuns(["warning[WD001]: a", "warning[WD001]: b", "warning[WD001]: c"]), [[0, 3]]);
console.log("logruns-check: ok");
