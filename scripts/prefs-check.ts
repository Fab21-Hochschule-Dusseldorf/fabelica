// Self-check of src/prefs.ts (what is kept on this computer; nomospice's keys renamed): node scripts/prefs-check.ts (pnpm check runs it)
import assert from "node:assert/strict";

const kept = new Map<string, string>();
Object.defineProperty(globalThis, "localStorage", { configurable: true, value: { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, String(v)), removeItem: (k: string) => void kept.delete(k) } });
kept.set("nomospice.panelShare", "0.4");
kept.set("nomospice.recentParts", '[{"symbol":"res"}]');
kept.set("fabelica.recentParts", '[{"symbol":"cap"}]'); // (the new name has one already: that one counts)
kept.set("fabelica.coupling", "{not json");

const { prefs } = await import("../src/prefs.ts");
assert.equal(prefs.panelShare.get(), 0.4, "read from its old name where the new one has none");
assert.deepEqual(prefs.recentParts.get(), [{ symbol: "cap" }], "the new name's own value, not the old one's");
assert.equal(kept.get("nomospice.panelShare"), "0.4", "the old key stays");
assert.equal(kept.get("nomospice.recentParts"), '[{"symbol":"res"}]', "the old key stays");
prefs.panelShare.clear();
assert.equal(prefs.panelShare.get(), 0, "reset: the default, not the old name's value again");
// (another window, a later start: renamed once, never again)
kept.set("nomospice.panelShare", "0.7");
const again = (await import("../src/prefs.ts?again")).prefs;
assert.equal(again.panelShare.get(), 0, "renamed once: not again in a later session");

assert.equal(prefs.coupling.get(), undefined, "a coupling that cannot be read: undefined (the defaults then)");
assert.equal(prefs.annotationsFolded.get(), true, "annotations folded unless shown");
prefs.annotationsFolded.set(false);
assert.equal(kept.get("fabelica.editor.annotations"), "shown");
assert.equal(prefs.exportCycle.get(), "0.1");
assert.equal(prefs.startTimes("/a/B.mo").get(), null);
prefs.startTimes("/a/B.mo").set({ compile: 120 });
assert.deepEqual(prefs.startTimes("/a/B.mo").get(), { compile: 120 });
assert.equal(kept.get("fabelica.start:/a/B.mo"), '{"compile":120}');
kept.set("fabelica.recentMo", '["A.B", 3, "C"]');
assert.deepEqual(prefs.recentMo.get(), ["A.B", "C"], "a list's entries of another type left out");
assert.equal(prefs.theme.get(), null);
prefs.theme.set("dark");
assert.equal(prefs.theme.get(), "dark");
console.log("prefs-check: ok");
