// Settings in one place (⌘,): every setting fabelica keeps, by where it is kept — this computer, the
// document's folder (fabelica.json), the model itself. Each page is the dialog it was before, shown
// inline (InlineModal): its OK saves, as there, and closes the window.
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MoLibrariesDialog } from "./MoLibraries";
import { CCompilerDialog } from "./CCompiler";
import { LanguageModelDialog } from "./RequirementsPanel";
import { isModelicaDoc, useS } from "./store";
import { closeDialog, InlineModal } from "./ui/dialog";
import { prefs } from "./prefs";
import { cn } from "@/lib/utils";

export type SettingsPage = "general" | "mo-libraries" | "spice-libraries" | "c-compiler" | "language-model" | "coupling" | "model" | "files";

/** The pages by scope, each with its name and whether it is for a Modelica diagram, a schematic, or both. */
const PAGES: [string, [SettingsPage, string, "mo" | "spice" | "both"][]][] = [
  ["This computer", [["general", "General", "both"], ["mo-libraries", "Modelica libraries", "mo"], ["c-compiler", "C compiler", "both"], ["language-model", "Language model", "both"], ["spice-libraries", "SPICE model libraries", "spice"], ["files", "Where it is kept", "both"]]],
  ["This folder · fabelica.json", [["coupling", "Coupling: OPC UA, PROFINET, MQTT", "mo"]]],
  ["This model · .mo", [["model", "Experiment, libraries used", "mo"]]],
];

/** The page ⌘, opens on: a diagram's libraries, a schematic's model libraries. */
export const defaultPage = (path: string | null): SettingsPage => (isModelicaDoc(path) ? "mo-libraries" : "spice-libraries");

function General() {
  const dark = () => document.documentElement.classList.contains("dark");
  const [isDark, setDark] = useState(dark);
  return (
    <div className="flex flex-col gap-3 px-4 py-3 text-xs">
      <div className="text-base font-medium text-text-strong">General</div>
      <label className="flex items-center gap-2"><input type="checkbox" checked={isDark} onChange={() => (window.dispatchEvent(new Event("nomospice:theme")), setTimeout(() => setDark(dark()), 50))} />Dark theme</label>
      <div className="flex items-center gap-2">
        <button type="button" className="h-6 rounded-control border border-border-control px-2 hover:bg-surface-hover" onClick={() => prefs.panelShare.clear()}>Reset the bottom panel's height</button>
        <span className="text-text-tertiary">its next opening at the default height</span>
      </div>
      <p className="text-text-tertiary">Kept on this computer, for every window: the theme, the panel's height, the parts and classes placed last. The other pages say where theirs are kept.</p>
    </div>
  );
}

function ModelPage() {
  return (
    <div className="flex flex-col gap-2 px-4 py-3 text-xs text-text-secondary">
      <div className="text-base font-medium text-text-strong">Experiment, libraries used</div>
      <p>A model keeps these in its own text, so they go wherever the .mo file goes:</p>
      <ul className="ml-4 list-disc">
        <li><b>The experiment</b>: StopTime, Interval and the solver, in <b>Properties</b> with nothing selected (its <code>experiment</code> annotation).</li>
        <li><b>The libraries' versions it was made with</b>: its <code>uses</code> annotation, checked and written on the page Modelica libraries.</li>
      </ul>
    </div>
  );
}

/** Where each setting is kept, as the core says (settings_overview): its scope, its file, its value now
 *  (the language model's key never: it lives in memory alone). */
const NAMES: Record<string, string> = { cCompiler: "C compiler", modelicaLibraries: "Modelica libraries (yours)", languageModel: "Language model", spiceLibraries: "SPICE model libraries", coupling: "Coupling", libraries: "Modelica libraries (the project's)", learn: "Learned controllers' training", prove: "Proof setups" };
function Files() {
  type Row = { key: string; scope: string; file: string | null; value?: unknown };
  const [rows, setRows] = useState<Row[] | null | "none">(null);
  const path = useS((s) => s.path), unwritten = useS((s) => s.unwritten);
  const dir = path && path !== unwritten ? path.replace(/[\\/][^\\/]*$/, "") : null;
  useEffect(() => void invoke<{ settings: Row[] }>("settings_overview", { dir }).then((r) => setRows(r.settings), () => setRows("none")), [dir]);
  const shown = (v: unknown) => (v == null ? "–" : typeof v === "string" ? v : JSON.stringify(v));
  return (
    <div className="flex flex-col gap-2 px-4 py-3 text-xs">
      <div className="text-base font-medium text-text-strong">Where it is kept</div>
      <p className="text-text-tertiary">Each setting with where it applies (this computer, or the document's folder{dir ? "" : ": save the diagram first"}), its file and its value now.</p>
      {rows === null && <div className="text-text-tertiary">Reading …</div>}
      {rows === "none" && <div className="text-text-tertiary">This build does not list it.</div>}
      {Array.isArray(rows) && (
        <table className="w-full table-fixed border-collapse">
          <thead><tr className="text-left text-2xs text-text-tertiary"><th className="w-[24%] py-1 font-normal">setting</th><th className="w-[12%] py-1 font-normal">where</th><th className="w-[34%] py-1 font-normal">file</th><th className="py-1 font-normal">now</th></tr></thead>
          <tbody>{rows.map((r) => (
            <tr key={r.key} className="border-t border-border-subtle align-top">
              <td className="py-1">{NAMES[r.key] ?? r.key}</td>
              <td className="py-1 text-text-secondary">{r.scope === "app" ? "this computer" : "this folder"}</td>
              <td className="py-1 font-mono text-2xs break-all text-text-secondary">{r.file ?? "–"}</td>
              <td className="py-1 font-mono text-2xs break-all text-text-secondary">{shown(r.value).slice(0, 160)}</td>
            </tr>
          ))}</tbody>
        </table>
      )}
    </div>
  );
}

/** The settings window, open on `page` (none: the document's default). */
export function SettingsDialog({ page: first, render }: { page?: SettingsPage; render: (page: SettingsPage) => React.ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  const path = useS((s) => s.path);
  const [page, setPage] = useState<SettingsPage>(first ?? defaultPage(path));
  useEffect(() => ref.current?.showModal(), []);
  // (another page asked for while it is open: that one)
  useEffect(() => void (first && setPage(first)), [first]);
  // (the focus on the page shown, not on the first of the list, which showModal gives it)
  useEffect(() => ref.current?.querySelector<HTMLElement>('[aria-current="page"]')?.focus(), [page]);
  const kind = isModelicaDoc(path) ? "mo" : "spice";
  const body = page === "general" ? <General /> : page === "model" ? <ModelPage /> : page === "files" ? <Files />
    : page === "mo-libraries" ? <MoLibrariesDialog /> : page === "c-compiler" ? <CCompilerDialog /> : page === "language-model" ? <LanguageModelDialog /> : render(page);
  return (
    <dialog ref={ref} onClose={closeDialog} aria-label="Settings" className="m-auto flex h-[640px] max-h-[90vh] w-[980px] max-w-[95vw] overflow-hidden rounded-float border border-menu-border bg-menu-bg p-0 text-text shadow-dialog backdrop:bg-scrim open:flex">
      <nav aria-label="Settings pages" className="flex w-[240px] shrink-0 flex-col gap-0.5 overflow-y-auto border-r border-border py-2 text-xs">
        <div className="px-3 pb-2 text-sm font-medium text-text-strong">Settings</div>
        {PAGES.map(([scope, pages]) => (
          <div key={scope} className="flex flex-col">
            <div className="px-3 pt-2 pb-1 text-2xs font-medium tracking-wide text-text-tertiary uppercase">{scope}</div>
            {pages.map(([k, label, forKind]) => (
              <button key={k} type="button" onClick={() => setPage(k)} aria-current={page === k ? "page" : undefined}
                className={cn("px-3 py-1 text-left hover:bg-surface-hover", page === k && "border-l-2 border-selection bg-selection/10 font-medium text-text-strong", forKind !== "both" && forKind !== kind && "text-text-tertiary")}
                title={forKind !== "both" && forKind !== kind ? (forKind === "mo" ? "For Modelica diagrams" : "For SPICE schematics") : undefined}>{label}</button>
            ))}
          </div>
        ))}
        <button type="button" onClick={closeDialog} className="mx-3 mt-auto h-6 rounded-control border border-border-control text-text-secondary hover:bg-surface-hover">Close</button>
      </nav>
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <InlineModal.Provider value={true}><div key={page} className="flex min-h-0 flex-1 flex-col overflow-y-auto">{body}</div></InlineModal.Provider>
      </div>
    </dialog>
  );
}
