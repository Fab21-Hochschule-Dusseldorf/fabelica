// The Modelica Libraries dialog: the libraries a diagram's classes are looked up in (the
// project's, the user's for every project, what comes with fabelica), each with its packages and
// their versions; folders and libraries of GitHub's added, their version changed, and the
// diagram's `uses` annotation held against what is loaded (src-tauri/src/modelica/libs.rs).
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, message } from "@tauri-apps/plugin-dialog";
import { Button } from "./ui/button";
import { closeDialog as close, Modal } from "./ui/dialog";
import { commit, dirOf, isModelicaDoc, setLibraries, setView, useS } from "./store";
import type { Item } from "./types";
import { cn } from "./lib/utils";

type Package = { name: string; version: string; path: string };
type Library = { entry: string; scope: "project" | "user" | "folder" | "builtin"; path: string | null; source: string | null; reference: string | null; missing: boolean; packages: Package[]; hidden: string[] };
type Use = { name: string; wanted: string; loaded: string; found: boolean; builtin: boolean; mismatch: boolean };
type Listing = { libraries: Library[]; uses: Use[]; user: string[]; store: string };

const INPUT = "h-6 min-w-0 rounded-control border border-border-control bg-surface-panel px-1.5 font-mono text-xs text-text";
const github = (source: string, reference: string) => `github:${source}@${reference}`;
/** A change of a list of libraries, as the core takes it (`ListChange`): an entry added at its end
 *  (unless it is there), taken out, or put in another's place. */
type Change = { add?: string; remove?: string; replace?: [string, string] };
/** A list with a change applied: for a window's own list, a diagram in no project yet (the core's
 *  `changed_list` does the kept ones). */
function changed(list: string[], c: Change): string[] {
  let out = [...list];
  if (c.replace) {
    const at = out.indexOf(c.replace[0]);
    if (at < 0) throw `${c.replace[0]} is no longer in the list: choose again`;
    out[at] = c.replace[1];
  }
  if (c.add && !out.includes(c.add)) out.push(c.add);
  if (c.remove) out = out.filter((e) => e !== c.remove);
  return out.filter((e, k) => out.indexOf(e) === k);
}

/** A library of GitHub's being added or its version changed: what was typed, then its versions. */
type Asking = { scope: "project" | "user"; replace?: string; source: string; versions?: string[]; version?: string; newest?: string };

export function MoLibrariesDialog() {
  const path = useS((s) => s.path), libraries = useS((s) => s.libraries), items = useS((s) => s.items), unwritten = useS((s) => s.unwritten);
  const inProject = isModelicaDoc(path) && path !== unwritten && !!dirOf(path);
  const [list, setList] = useState<Listing | null>(null);
  const [busy, setBusy] = useState(""), [err, setErr] = useState("");
  const [asking, setAsking] = useState<Asking | null>(null);

  const asked = useRef(0);
  const load = useCallback(async () => {
    const s = useS.getState(), n = ++asked.current;
    // (the Text view: what is typed; the Icon view: the diagram the icon is of, its items are the icon's)
    const text = !isModelicaDoc(s.path) ? null : s.view === "text" && s.text != null ? s.text : s.view === "icon" && s.icon ? s.icon.text
      : await invoke<string>("mo_text", { items: s.items }).catch(() => null);
    const got = await invoke<Listing>("mo_libraries", { libraries: s.libraries, text, dir: dirOf(s.path) });
    // (asked again meanwhile: that answer is the newer one, whichever comes first)
    if (n === asked.current) setList(got);
  }, []);
  useEffect(() => void load().catch((e) => setErr(String(e))), [load, libraries, items]);

  /** One of the two lists changed: the project's (its fabelica.json), the user's for every project.
   *  The core changes the list as it is kept then, under its lock, and tells what it is now: a
   *  change another window made meanwhile stays, as does an entry this dialog does not show (one
   *  the user's list has that the project lists too). A diagram not saved yet has no project: its
   *  window's own list. */
  const change = async (scope: "project" | "user", c: Change) => {
    const s = useS.getState(), dir = isModelicaDoc(s.path) && s.path !== s.unwritten ? dirOf(s.path) : null;
    if (scope === "user") await invoke("mo_user_libraries", { change: c });
    else {
      // (the project of the diagram the change was asked for: its folder as it was then; another
      // document in this window meanwhile gets nothing of it)
      const list = dir ? await invoke<string[]>("mo_project_libraries", { dir, change: c }) : changed(s.libraries, c);
      if (useS.getState().path !== s.path) return;
      await setLibraries(list);
    }
    await load();
  };
  const doing = async (what: string, f: () => Promise<unknown>) => {
    setBusy(what || "…"), setErr(""); // (busy whatever it is called: the buttons wait, a second click does it not twice)
    try { await f(); } catch (e) { setErr(String(e)); }
    setBusy("");
  };

  const addFolder = (scope: "project" | "user") => void open({ directory: true, title: "A folder of Modelica packages" }).then((d) => {
    if (typeof d === "string") void doing("", () => change(scope, { add: d }));
  });
  /** The versions of what was typed, asked of GitHub: the one typed chosen, else the latest release. */
  const findVersions = (a: Asking) => doing(`Asking GitHub for ${a.source.trim()}…`, async () => {
    const [source, typed, versions, why] = await invoke<[string, string | null, string[], string]>("mo_library_versions", { source: a.source });
    const all = typed && !versions.includes(typed) ? [typed, ...versions] : versions;
    if (!all.length) throw `${source} offers no version`;
    setAsking({ ...a, source, versions: all, version: typed ?? all[0], newest: versions[0] });
    if (why) setErr(why); // (GitHub told no versions: the one typed is offered as it is)
  });
  /** The chosen version installed (unless it is there) and listed: added, or in the place of the one it replaces. */
  const install = (a: Asking) => doing(`Installing ${a.source} ${a.version}…`, async () => {
    const entry = github(a.source, a.version!);
    const there = list?.libraries.some((l) => l.entry === entry && !l.missing);
    const at = useS.getState().path;
    // (installed, and read once as the compiler reads it: what stands in the way of using it is said here)
    const problems = there ? [] : await invoke<string[]>("mo_library_install", { entry });
    // (the dialog closed and another diagram in this window meanwhile: installed, not listed in that one's project)
    if (useS.getState().path !== at) return;
    await change(a.scope, a.replace ? { replace: [a.replace, entry] } : { add: entry });
    setAsking(null);
    if (problems.length) throw `${a.source} ${a.version} is installed, but:\n${problems.join("\n")}`;
  });
  const remove = async (l: Library) => {
    const scope = l.scope as "project" | "user";
    if (l.source && !l.missing) {
      const r = await message(`${l.source} ${l.reference} is taken off this list. Delete its downloaded files from this computer too? Another project that lists it would show it as not installed.`,
        { title: "Modelica Libraries", buttons: { yes: "Delete the files", no: "Keep the files", cancel: "Cancel" } });
      if (r === "Cancel") return;
      // (files that cannot be deleted: said, and the library stays listed)
      if (r === "Delete the files" || r === "Yes") return doing("", async () => (await invoke("mo_library_uninstall", { entry: l.entry }), await change(scope, { remove: l.entry })));
    }
    await doing("", () => change(scope, { remove: l.entry }));
  };
  /** The diagram's `uses` annotation written from what is loaded, or taken out. */
  const record = (on: boolean) => doing("", async () => {
    // (the Text and the Icon view: back to the diagram first, with what was typed or drawn there)
    if (useS.getState().view !== "diagram") await setView("diagram");
    const at = useS.getState().items;
    const next = await invoke<Item[]>("mo_set_uses", { items: at, libraries: useS.getState().libraries, record: on });
    if (useS.getState().items !== at) throw "the diagram changed meanwhile: again";
    commit(next, []);
  });

  const row = (l: Library, k: number) => (
    <li key={`${l.scope}:${l.entry}:${k}`} className="flex items-center gap-2 px-2 py-1.5 text-xs">
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5">
          {l.packages.map((p, j) => {
            // (a lower version beside a higher one in the same folder, a package an earlier library has: not loaded)
            const off = l.hidden.includes(p.name) || l.packages.findIndex((q) => q.name === p.name) !== j;
            return (
              <span key={`${p.name} ${p.version} ${j}`} title={off ? "not loaded: a library before this one, or a higher version beside it, has this package" : p.path}
                className={cn("whitespace-nowrap", off ? "text-text-tertiary line-through" : "text-text-strong")}>
                {p.name} <span className="font-mono text-2xs text-text-secondary">{p.version || "no version"}</span>
              </span>
            );
          })}
          {l.missing && <span className="text-status-warning">{l.source ? "not installed on this computer" : "folder not found"}</span>}
          {!l.missing && !l.packages.length && <span className="text-text-tertiary">no package found (a folder with a package.mo, or a .mo file)</span>}
        </div>
        {l.scope !== "builtin" && (
          <div className="truncate font-mono text-2xs text-text-tertiary" title={l.path ?? l.entry}>
            {l.source ? `github.com/${l.source} at ${l.reference}` : l.entry}{l.scope === "folder" && " (your library folder)"}
          </div>
        )}
      </div>
      {l.source && l.missing && <Button type="button" size="sm" disabled={!!busy} onClick={() => void install({ scope: l.scope as "project" | "user", source: l.source!, version: l.reference!, replace: l.entry })}>Install</Button>}
      {l.source && (l.scope === "project" || l.scope === "user") && (
        <Button type="button" size="sm" variant="ghost" disabled={!!busy} onClick={() => void findVersions({ scope: l.scope as "project" | "user", source: `${l.source}@${l.reference}`, replace: l.entry })}>Version…</Button>
      )}
      {(l.scope === "project" || l.scope === "user") && <Button type="button" size="sm" variant="ghost" disabled={!!busy} onClick={() => void remove(l)}>Remove</Button>}
    </li>
  );
  const section = (title: string, hint: string, scopes: Library["scope"][], add?: "project" | "user") => {
    const mine = (list?.libraries ?? []).filter((l) => scopes.includes(l.scope));
    return (
      <section className="flex flex-col gap-1">
        <h3 className="text-xs font-medium text-text-strong">{title} <span className="font-normal text-text-tertiary">{hint}</span></h3>
        <ul className="divide-y divide-border rounded-control border border-border">
          {mine.map(row)}
          {!mine.length && <li className="p-2 text-xs text-text-tertiary">None yet.</li>}
        </ul>
        {add && (asking && asking.scope === add ? (
          <div className="flex flex-wrap items-center gap-2 text-xs">
            {!asking.versions ? (<>
              <input aria-label="A repository of GitHub's" data-autofocus autoFocus placeholder="owner/repository, or its GitHub address" value={asking.source} spellCheck={false}
                onChange={(e) => setAsking({ ...asking, source: e.target.value })}
                onKeyDown={(e) => { e.stopPropagation(); if (e.key === "Enter") (e.preventDefault(), !busy && asking.source.trim() && void findVersions(asking)); }} className={cn(INPUT, "w-80")} />
              <Button type="button" size="sm" disabled={!!busy || !asking.source.trim()} onClick={() => void findVersions(asking)}>Find its versions</Button>
            </>) : (<>
              <span className="font-mono">{asking.source}</span>
              <select aria-label="Version" value={asking.version} onChange={(e) => setAsking({ ...asking, version: e.target.value })} className={cn(INPUT, "w-56")}
                // (Enter on it would submit the dialog's form, which closes it: the version chosen is installed instead)
                onKeyDown={(e) => { if (e.key === "Enter") (e.preventDefault(), !busy && void install(asking)); }}>
                {asking.versions.map((v, k) => <option key={v} value={v}>{v}{v === asking.newest && asking.versions!.length > 1 ? " (newest)" : ""}</option>)}
              </select>
              <Button type="button" size="sm" variant="primary" disabled={!!busy} onClick={() => void install(asking)}>{asking.replace ? "Use this version" : "Install"}</Button>
            </>)}
            <Button type="button" size="sm" variant="ghost" disabled={!!busy} onClick={() => setAsking(null)}>Cancel</Button>
          </div>
        ) : (
          <div className="flex gap-2">
            {/* (not before the lists are read: an entry added to a list not read would be written as the whole of it) */}
            <Button type="button" size="sm" disabled={!!busy || !list} onClick={() => addFolder(add)}>Add a folder…</Button>
            <Button type="button" size="sm" disabled={!!busy || !list} onClick={() => (setErr(""), setAsking({ scope: add, source: "" }))}>Add from GitHub…</Button>
          </div>
        ))}
      </section>
    );
  };
  const uses = list?.uses ?? [];
  return (
    <Modal title="Modelica Libraries" onSubmit={close} wide="xl" ok="Close" cancel={false}>
      <p className="text-xs text-text-secondary">
        A diagram places the classes of these libraries. They are looked up from top to bottom: the first library that has a package is the one loaded,
        of two versions in one folder the higher. A library of GitHub's is downloaded once, at the version chosen, and kept on this computer.
      </p>
      {inProject
        ? section("This project", `(${dirOf(path!)}: kept in its fabelica.json)`, ["project"], "project")
        // (a diagram not saved yet that has some: a recovered copy, an example of a folder with them)
        : libraries.length ? section("This window", "(a project's once the diagram is saved)", ["project"], "project")
        : <p className="text-xs text-text-tertiary">This project: save the diagram first. A project is the diagram's folder, and its libraries are kept there.</p>}
      {section("Every project", "(yours, on this computer)", ["user", "folder"], "user")}
      {section("With fabelica", "", ["builtin"])}
      {isModelicaDoc(path) && (
        <section className="flex flex-col gap-1">
          <h3 className="text-xs font-medium text-text-strong">This diagram's versions <span className="font-normal text-text-tertiary">(its <code>uses</code> annotation, as every Modelica tool reads it)</span></h3>
          {uses.length ? (
            <ul className="divide-y divide-border rounded-control border border-border">
              {uses.map((u) => (
                <li key={u.name} className="flex items-baseline gap-3 px-2 py-1 text-xs">
                  <span className="w-48 shrink-0 truncate text-text-strong">{u.name} <span className="font-mono text-2xs text-text-secondary">{u.wanted}</span></span>
                  <span className={cn("min-w-0 flex-1", u.mismatch ? "text-status-warning" : "text-text-secondary")}>
                    {!u.found ? "⚠ no such library in the lists above" : u.mismatch ? `⚠ loaded is ${u.loaded}${u.builtin ? " (this fabelica's)" : ": change the library's version above, or record the loaded one"}` : u.loaded && u.loaded !== u.wanted ? `loaded is ${u.loaded}, which stands in for it` : "loaded"}
                  </span>
                </li>
              ))}
            </ul>
          ) : <p className="text-xs text-text-tertiary">The diagram names no versions: it takes the libraries as they are loaded.</p>}
          <div className="flex gap-2">
            <Button type="button" size="sm" disabled={!!busy} onClick={() => void record(true)}>{uses.length ? "Record the loaded versions again" : "Record the loaded versions"}</Button>
            {!!uses.length && <Button type="button" size="sm" variant="ghost" disabled={!!busy} onClick={() => void record(false)}>Name no versions</Button>}
          </div>
        </section>
      )}
      {busy && <p className="text-2xs text-text-secondary">{busy}</p>}
      {err && <p className="whitespace-pre-wrap text-2xs text-status-warning">⚠ {err}</p>}
      {list && <p className="truncate text-2xs text-text-tertiary" title={list.store}>Downloaded libraries are kept in {list.store}</p>}
    </Modal>
  );
}
