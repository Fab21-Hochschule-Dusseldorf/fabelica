// The bottom panel's Tests tab (fabelica#29): a test file's cases, by default the tests.json beside
// the diagram, run against the diagram as it is in this window (the cases' other models as saved).
// Each case green or red with its points; a click shows its checks and plots each expression with
// the value it should have. The command line runs the same file: fabelica --mo-test tests.json.
import { useEffect, useRef } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { applyView, dirOf, fileName, useS } from "./store";
import { Chart } from "./LinearPanel";
import { setTask } from "./activity";
import { useSize } from "./lib/useSize";
import { cn } from "@/lib/utils";

// (a requirement's: its verdict in words, "holds", "violated", "not tested")
type Check = { at: number | null; expr: string; value: number | string; actual: number | string | null; passed: boolean; error?: string; curve?: { t: number[]; y: number[] } };
type Case = { name: string; points: number; of: number; passed: boolean; seconds: number; checks: Check[]; error?: string };
type Result = { points: number; of: number; passed: number; failed: number; tests: Case[] };

/** The tab's state, kept while other tabs are shown: the test file (none: the diagram's folder's
 *  tests.json), the last result, the case shown. */
export const useTests = create<{ file: string; busy: boolean; error: string; result: Result | null; shown: number; doc: number }>(() => ({ file: "", busy: false, error: "", result: null, shown: -1, doc: -1 }));
useTests.subscribe((t) => setTask("tests", t.busy ? { label: "Tests", detail: "running the cases", panel: "tests" } : null));

const BTN = "h-6 rounded-control border border-border-control bg-surface-panel px-2 text-2xs text-text hover:bg-surface-hover disabled:opacity-40";
const HEAD = "mb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase";
const fmt = (v: number | string | null, d = 5) => (typeof v === "string" ? v : v == null || !Number.isFinite(v) ? "–" : v !== 0 && (Math.abs(v) < 1e-3 || Math.abs(v) >= 1e5) ? v.toExponential(d - 1) : String(Number(v.toPrecision(d))));
const sep = (p: string) => (p.includes("\\") && !p.includes("/") ? "\\" : "/");

export function TestsPanel() {
  const path = useS((s) => s.path), doc = useS((s) => s.doc);
  const { file, busy, error, result, shown } = useTests();
  const area = useRef<HTMLDivElement>(null), size = useSize(area);
  // (another document: its own folder's tests.json, the last result not its)
  useEffect(() => {
    if (useTests.getState().doc === doc) return;
    useTests.setState({ file: "", result: null, error: "", shown: -1, doc });
  }, [doc]);
  const dir = dirOf(path);
  const testFile = file || (dir ? `${dir}${dir.endsWith(sep(dir)) ? "" : sep(dir)}tests.json` : "");

  const choose = async () => {
    const p = await open({ defaultPath: dir ?? undefined, filters: [{ name: "Test file", extensions: ["json"] }] });
    if (typeof p === "string") useTests.setState({ file: p, result: null, error: "", shown: -1 });
  };
  const runAll = async () => {
    if (!testFile || useTests.getState().busy) return;
    useTests.setState({ busy: true, error: "", result: null, shown: -1 });
    try {
      // (the diagram as it is in the window, its Text view's edits taken first)
      if (useS.getState().view !== "diagram") await applyView();
      const { items, path, libraries } = useS.getState();
      const r = await invoke<Result>("mo_test", { file: testFile, items, path, libraries });
      if (useS.getState().doc === doc) useTests.setState({ result: r, shown: r.tests.findIndex((c) => !c.passed) });
    } catch (e) {
      if (useS.getState().doc === doc) useTests.setState({ error: String(e) });
    } finally {
      useTests.setState({ busy: false });
    }
  };

  const open_ = result && shown >= 0 ? result.tests[shown] : null;
  return (
    <div className="flex h-full min-h-0 gap-3 font-sans text-xs">
      <div className="flex w-[19rem] shrink-0 flex-col gap-2 overflow-auto pr-3">
        <div>
          <div className={HEAD}>Test file</div>
          <div className="truncate font-mono text-2xs text-text-secondary" title={testFile}>{testFile ? fileName(testFile) : "save the diagram first: its folder's tests.json"}</div>
          <div className="mt-1 flex flex-wrap gap-1">
            <button type="button" disabled={!testFile || busy} onClick={() => void runAll()} className="h-6 rounded-control bg-selection px-3 text-2xs font-medium text-white disabled:opacity-40">{busy ? "Running …" : "Run all"}</button>
            <button type="button" className={BTN} disabled={busy} onClick={() => void choose()}>Open test file…</button>
          </div>
        </div>
        {result && (
          <div className="text-2xs text-text-secondary">
            <b className="text-text-strong">{fmt(result.points, 4)} of {fmt(result.of, 4)} points</b> · {result.passed} passed{result.failed ? `, ${result.failed} failed` : ""}
          </div>
        )}
        {result?.tests.map((c, k) => (
          <button key={k} type="button" onClick={() => useTests.setState({ shown: k })}
            className={cn("flex items-center gap-1.5 rounded-control px-1.5 py-0.5 text-left hover:bg-surface-hover", k === shown && "bg-surface-hover")}>
            <span className={cn("w-3 shrink-0 text-center font-bold", c.passed ? "text-status-success" : "text-status-danger")} aria-label={c.passed ? "passed" : "failed"}>{c.passed ? "✓" : "✗"}</span>
            <span className="min-w-0 flex-1 truncate">{c.name}</span>
            <span className="shrink-0 font-mono text-2xs text-text-tertiary">{fmt(c.points, 3)}/{fmt(c.of, 3)} · {fmt(c.seconds, 2)} s</span>
          </button>
        ))}
        {error && <div className="text-2xs whitespace-pre-wrap text-status-danger">{error}</div>}
      </div>
      <div ref={area} className="flex min-w-0 flex-1 flex-col gap-2 overflow-auto">
        {!open_ && <p className="text-text-tertiary">{result ? "Click a case: its checks, and each expression over time with the value it should have." : "Run all: each case of the test file runs its model with its inputs and parameters, and its values are checked against those it should have, its requirements' verdicts against theirs (Reference > Command line: A test file)."}</p>}
        {open_ && (
          <>
            {open_.error && <div className="text-2xs whitespace-pre-wrap text-status-danger">{open_.error}</div>}
            <table className="w-full max-w-[44rem] border-collapse font-mono text-2xs">
              <thead><tr className="text-left text-text-tertiary"><th className="py-0.5 font-normal" /><th className="py-0.5 font-normal">expression</th><th className="py-0.5 font-normal">at s</th><th className="py-0.5 font-normal">should be</th><th className="py-0.5 font-normal">is</th></tr></thead>
              <tbody>
                {open_.checks.map((c, k) => (
                  <tr key={k}>
                    <td className={cn("py-0.5 pr-1", c.passed ? "text-status-success" : "text-status-danger")}>{c.passed ? "✓" : "✗"}</td>
                    <td className="py-0.5">{c.expr}</td>
                    <td className="py-0.5 text-text-tertiary">{fmt(c.at)}</td>
                    <td className="py-0.5">{fmt(c.value)}</td>
                    <td className="py-0.5 font-medium text-text-strong">{c.error ?? fmt(c.actual)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {/* (each expression once: its curve, the values it should have as marks, which the
                plot's range takes in by a curve of no length each) */}
            {[...new Set(open_.checks.filter((c) => c.curve).map((c) => c.expr))].map((e) => {
              const cs = open_.checks.filter((c) => c.expr === e && c.curve), curve = cs[0].curve!;
              const at = (c: Check) => c.at ?? curve.t[curve.t.length - 1];
              return (
                <div key={e}>
                  <div className="font-mono text-2xs text-text-strong">{e}</div>
                  <Chart w={Math.max(320, size.w - 12)} h={140} xLabel="t in s" yLabel={e}
                    curves={[{ k: 2, x: curve.t, y: curve.y }, ...cs.map((c) => ({ k: 0, x: [at(c), at(c)], y: [c.value as number, c.value as number] }))]}
                    marks={cs.map((c) => ({ x: at(c), y: c.value as number, label: `should be ${fmt(c.value)}` }))} />
                </div>
              );
            })}
          </>
        )}
      </div>
    </div>
  );
}
