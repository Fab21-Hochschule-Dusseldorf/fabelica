// The C Compiler dialog: the compiler fabelica builds with (an exported FMU's binary, an FMU
// block's library from its sources): the first one found, another chosen, or Zig downloaded where
// the computer has none (src-tauri/src/modelica/cc.rs).
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "./ui/button";
import { closeDialog as close, Modal } from "./ui/dialog";
import { cn } from "./lib/utils";

type Compiler = { path: string; version: string; from: string };
type State = { setting: string | null; using: { ok?: Compiler; error?: string }; found: Compiler[]; offer: { file: string; mb: number; version: string } | null };

const MAC = navigator.userAgent.includes("Mac");

export function CCompilerDialog() {
  const [st, setSt] = useState<State | null>(null);
  const [busy, setBusy] = useState(""), [err, setErr] = useState(""), [checked, setChecked] = useState("");
  const load = useCallback(() => invoke<State>("cc_state").then(setSt, (e) => setErr(String(e))), []);
  useEffect(() => void load(), [load]);
  const check = async () => {
    setBusy("Building a library with it…"); setErr(""); setChecked("");
    await invoke<string>("cc_check").then(setChecked, (e) => setErr(String(e)));
    setBusy("");
  };
  const choose = async (path: string | null) => {
    setErr(""); setChecked("");
    await invoke("cc_set", { path }).catch((e) => setErr(String(e)));
    await load();
  };
  const other = async () => {
    const p = await open({ multiple: false, directory: false, title: "The C compiler: cc, clang, gcc or zig" });
    if (typeof p === "string") await choose(p);
  };
  const download = async () => {
    if (!st?.offer) return;
    setBusy(`Downloading Zig ${st.offer.version} (${st.offer.mb} MB) from ziglang.org…`); setErr(""); setChecked("");
    const zig = await invoke<string>("cc_download").then((p) => p, (e) => (setErr(String(e)), null));
    // (chosen: beside a compiler found first, Automatic would keep that one, and one set before, gone
    // or broken, would stay)
    if (zig) await choose(zig);
    else await load();
    setBusy("");
    // (its first build makes its C library for this computer: seconds, once)
    if (zig) await check();
  };
  const set = st?.setting ?? null, found = st?.found ?? [];
  // (Zig offered also beside a compiler found: one that fails the Check needs another)
  const offered = !!st && (!found.length || (!!st.offer && !found.some((c) => /zig(\.exe)?$/i.test(c.path))));
  const row = (key: string, on: boolean, pick: () => void, title: React.ReactNode, sub?: React.ReactNode) => (
    <li key={key}>
      <label className={cn("flex cursor-pointer items-baseline gap-2 px-2 py-1 text-xs", on && "bg-selection-soft")}>
        {/* (clicked while chosen too: Other… opens its picker again for another program) */}
        <input type="radio" name="cc" checked={on} onChange={pick} onClick={on ? pick : undefined} disabled={!!busy} />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-text-strong">{title}</span>
          {sub && <span className="block truncate text-2xs text-text-secondary">{sub}</span>}
        </span>
      </label>
    </li>
  );
  return (
    <Modal title="C Compiler" onSubmit={close} wide ok="Close" cancel={false}>
      <p className="text-xs text-text-secondary">
        fabelica builds with a C compiler: the binary of an exported FMU, the library of an FMU block that brings its sources only. Automatic takes the first one found; or choose one.
      </p>
      {st && (st.using.ok
        ? <p className="text-xs">In use: <span className="font-mono text-text-strong">{st.using.ok.path}</span> <span className="text-text-secondary">({st.using.ok.from}) {st.using.ok.version}</span></p>
        : <p className="whitespace-pre-wrap text-xs text-status-warning">⚠ {st.using.error}</p>)}
      {st && (
        <ul className="divide-y divide-border rounded-control border border-border">
          {row("auto", set == null, () => void choose(null), "Automatic", found.length ? `the first found: ${found[0].path}` : "none is found")}
          {found.map((c) => row(c.path, set === c.path, () => void choose(c.path), <span className="font-mono">{c.path}</span>, `${c.from}: ${c.version}`))}
          {row("other", set != null && !found.some((c) => c.path === set), () => void other(), set != null && !found.some((c) => c.path === set) ? <span className="font-mono">{set}</span> : "Other…", "a program of your own: cc, clang, gcc or zig")}
        </ul>
      )}
      {st && offered && (
        <section className="flex flex-col gap-1.5 rounded-control border border-border p-2">
          <p className="text-xs text-text-strong">{found.length ? "Or Zig, where the compiler found does not build:" : "This computer has no C compiler fabelica finds."}</p>
          {st.offer ? (
            <>
              <div><Button type="button" size="sm" variant="primary" disabled={!!busy} onClick={() => void download()}>Download Zig {st.offer.version} ({st.offer.mb} MB)</Button></div>
              <p className="text-2xs text-text-secondary">
                Zig brings clang with the C libraries of every system (MIT license). It comes from ziglang.org, is checked against its published SHA-256 and is kept in fabelica's data folder for every project.
                {MAC && !found.length && " Or install Apple's command line tools: in Terminal, xcode-select --install."}
              </p>
            </>
          ) : <p className="text-2xs text-text-secondary">Install cc, clang or gcc, or choose one with Other….</p>}
        </section>
      )}
      <div className="flex items-center gap-2">
        <Button type="button" size="sm" disabled={!!busy || !st?.using.ok} onClick={() => void check()}>Check</Button>
        <span className="text-2xs text-text-tertiary">builds a small library as an FMU's is built</span>
      </div>
      {busy && <p className="text-2xs text-text-secondary">{busy}</p>}
      {checked && <p className="text-2xs text-status-success">✓ {checked}</p>}
      {err && <p className="whitespace-pre-wrap text-2xs text-status-warning">⚠ {err}</p>}
    </Modal>
  );
}
