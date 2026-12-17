// The 3D view in a window of its own (`?view3d=<the document's window>`): what its document sends it
// (its diagram, selection, run, looks), the whole window its; what it does to the document (a part
// selected, its masses written, its faceplate, its properties, its position plotted) sent back.
import { useEffect, useState } from "react";
import { emitTo } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { message } from "@tauri-apps/plugin-dialog";
import { addTrace, loadSymbols, openFaceplate, setCommitSink, useS } from "./store";
import { MoInspector } from "./MoPanels";
import { commitOn, makeLookOn, setDocSink, View3D, type DocAct, type LookAct } from "./View3D";
import { initializeTheme } from "./lib/theme";
import type { Item } from "./types";

type S = ReturnType<typeof useS.getState>;
/** What a document sends its 3D window as it changes (its run's progress apart, `3d:mo`). */
interface View3DState { items: Item[]; path: string | null; libraries: string[]; sel: number[]; doc: number; moMode: S["moMode"]; view: S["view"]; unwritten: string | null; sim: S["sim"]; /** its 3D window's last edit taken (or refused) */ seq: number }
// (the document's side: its 3D window's last edit taken or refused; the window's: its last edit sent)
let applied = 0, sent = 0, sentAt = 0;
/** The window's edits sent so far: a menu command after them waits for them in the document. */
export const sentEdits = () => sent;
// (the document's side: its 3D window's menu commands waiting for the edits sent before them)
let waiting: { after: number; run: () => void }[] = [];
const flush = (all = false) => void ((due) => ((waiting = waiting.filter((w) => !due.includes(w))), due.forEach((w) => w.run())))(waiting.filter((w) => all || w.after <= applied));
/** A menu command of the 3D window's (`id`), in the document once the edits sent before it (`after`) are taken
 *  (or refused): an edit left in a field there comes before the Save chosen after it. Two seconds at most. */
export function relay3dMenu(p: { id: string; after: number }, run: (id: string) => void) {
  const w = { after: p.after, run: () => run(p.id) };
  if (applied >= p.after) return w.run();
  waiting.push(w);
  setTimeout(() => waiting.includes(w) && ((waiting = waiting.filter((x) => x !== w)), w.run()), 2000);
}
const stateOf = (): View3DState => {
  const s = useS.getState();
  return { seq: applied, items: s.items, path: s.path, libraries: s.libraries, sel: s.sel, doc: s.doc, moMode: s.moMode, view: s.view, unwritten: s.unwritten, sim: s.sim && ({ run: s.sim.run && { id: s.sim.run.id, vectors: s.sim.run.vectors }, shapes: s.sim.shapes, msl: s.sim.msl, up: s.sim.up, units: s.sim.units } as S["sim"]) };
};

/** The document's side of its 3D window: whether it is out; sent what it shows as that changes; what
 *  the window does to the document, done. */
export function useView3dOut() {
  const [out, setOut] = useState(false);
  useEffect(() => {
    const me = getCurrentWebviewWindow(), to = `view3d-${me.label}`;
    // (a window new: its edits counted from 0 again; what waited for the one before, done)
    const hello = me.listen<string>("3d:hello", ({ payload }) => payload === to && ((applied = 0), flush(true), setOut(true), void emitTo(to, "3d:state", stateOf()), void emitTo(to, "3d:mo", useS.getState().mo), void emitTo(to, "3d:at", useS.getState().at)));
    const closed = me.listen<string>("3d:closed", ({ payload }) => payload === to && setOut(false));
    const did = me.listen<DocAct>("3d:do", ({ payload: a }) => {
      if (a.what === "sel") useS.setState({ sel: a.sel });
      // (refused, the document changed meanwhile: the window's copy, which shows its edit already, as the document is)
      else if (a.what === "commit") {
        applied = Math.max(applied, a.seq ?? 0);
        // (refused, or failed: the window's copy as the document is, said there)
        let why: string | null;
        try {
          why = commitOn(a, false);
        } catch (e) {
          why = String(e);
        }
        if (why) void emitTo(to, "3d:state", stateOf()), void emitTo(to, "3d:refused", why);
        flush();
      }
      else if (a.what === "faceplate") openFaceplate(a.inst);
      else if (a.what === "edit") useS.setState({ sel: [a.index], dialog: { k: "edit", index: a.index } });
      else if (a.what === "trace") void (async () => { for (const n of a.names) await addTrace(n, n, a.unit); })();
    });
    // (its look made here, where the document is: what went wrong answered)
    const look = me.listen<LookAct & { id: string }>("3d:look", ({ payload: a }) => void makeLookOn(a).then((err) => emitTo(to, "3d:looked", { id: a.id, err })));
    return () => void Promise.all([hello, closed, did, look]).then((fs) => fs.forEach((f) => f()));
  }, []);
  useEffect(() => {
    if (!out) return;
    const to = `view3d-${getCurrentWebviewWindow().label}`;
    // (`at` none yet: the first change sends it, one since its hello's too)
    let last: unknown[] = [], mo: unknown = null, at: number | null | undefined;
    // (the store as it is now, not the state handed over: a change made in a listener before this one, the cursor's
    // `at`, comes to the later listeners first, then the state from before it)
    return useS.subscribe(() => {
      const x = useS.getState();
      const now = [x.items, x.path, x.libraries, x.sel, x.doc, x.moMode, x.view, x.unwritten, x.sim?.run, x.sim?.shapes, x.sim?.up, x.sim?.units];
      if (now.some((v, k) => v !== last[k])) (last = now), void emitTo(to, "3d:state", stateOf());
      if (x.mo !== mo) (mo = x.mo), void emitTo(to, "3d:mo", x.mo);
      // (the time cursor by itself: a playback moves it many times a second)
      if (x.at !== at) (at = x.at), void emitTo(to, "3d:at", x.at);
    });
  }, [out]);
  return out;
}

/** The 3D view in a window of its own. */
export function View3DWindow({ parent }: { parent: string }) {
  const path = useS((s) => s.path);
  useEffect(() => {
    initializeTheme();
    const me = getCurrentWindow().label, w = getCurrentWebviewWindow();
    setDocSink((a) => void emitTo(parent, "3d:do", a), (a) => new Promise((done) => {
      const id = crypto.randomUUID(), heard = w.listen<{ id: string; err: string | null }>("3d:looked", ({ payload: r }) => r.id === id && (done(r.err), void heard.then((f) => f())));
      void heard.then(() => emitTo(parent, "3d:look", { ...a, id }));
    }));
    // (what is the same as before, kept as it was: not a new array of the run's names for a selection,
    // which would build the scene anew, its camera lost; the run's looks as this window read them
    // again from their files, while the run is the same)
    const same = <T,>(was: T, now: T) => (JSON.stringify(was) === JSON.stringify(now) ? was : now);
    // (a state of the document's from before its last edit here was taken: not over that edit's copy; the next comes)
    // (three seconds at most: a document that counts no more as it did, come back, not followed never again)
    const st = w.listen<View3DState>("3d:state", ({ payload: p }) => (p.seq >= sent || Date.now() - sentAt > 3000) && useS.setState((s) => ({
      items: same(s.items, p.items), path: p.path, libraries: same(s.libraries, p.libraries), sel: same(s.sel, p.sel), doc: p.doc, moMode: p.moMode, unwritten: p.unwritten,
      view: p.view,
      sim: s.sim?.run?.id != null && s.sim.run.id === p.sim?.run?.id ? { ...s.sim, units: p.sim?.units ?? s.sim.units } : p.sim,
    })));
    // (a window of the 3D view: its parts' Position among their properties, as beside the diagram's)
    useS.setState({ show3d: true });
    // (a part's properties edited here: into the document, as the 3D view's own edits go)
    setCommitSink((base, items, sel) => void emitTo(parent, "3d:do", { what: "commit", base, items, sel: sel ?? [], seq: ((sentAt = Date.now()), ++sent) } satisfies DocAct));
    // (an edit of its refused, the document changed meanwhile: said here, where it was made)
    const refused = w.listen<string>("3d:refused", ({ payload }) => void message(payload, { title: "fabelica" }));
    const mo = w.listen<S["mo"]>("3d:mo", ({ payload }) => useS.setState({ mo: payload }));
    const at = w.listen<number | null>("3d:at", ({ payload }) => useS.setState({ at: payload }));
    // (its edits counted from 0, as the document will count them after this hello)
    void Promise.all([st, mo, at]).then(() => ((sent = 0), emitTo(parent, "3d:hello", me)));
    const closing = getCurrentWindow().onCloseRequested(() => void emitTo(parent, "3d:closed", me));
    return () => {
      void Promise.all([st, mo, at, closing, refused]).then((fs) => fs.forEach((f) => f()));
    };
  }, [parent]);
  useEffect(() => void getCurrentWindow().setTitle(`${path ? path.split(/[\\/]/).pop() : "fabelica"} — 3D`), [path]);
  // (its parts' classes, for their properties: as the document's window has them)
  const items = useS((s) => s.items);
  useEffect(() => void loadSymbols(items, undefined, { mo: true }).catch(() => {}), [items]);
  // (a part picked: its properties beside the view at once, as the document's window shows them; not in Real time)
  const part = useS((s) => s.sel.length === 1 && s.items[s.sel[0]]?.t === "sym" && s.moMode !== "realtime" && s.view === "diagram");
  return <div className="flex h-screen bg-surface-panel text-text"><div className="relative min-w-0 flex-1"><View3D detached /></div>{part && <MoInspector />}</div>;
}

/** The document's 3D view to a window of its own, or that one forward. */
export const view3dWindow = () => void invoke("view3d_window", { title: `${useS.getState().path?.split(/[\\/]/).pop() ?? "fabelica"} — 3D` }).catch((e) => void message(String(e), { title: "fabelica" }));
