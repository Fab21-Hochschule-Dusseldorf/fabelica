// A document's plot in a window of its own (Real time: the diagram gets the room). The document
// sends it its run and traces (`plot:state`); the runs' ticks come to it from the core as to the
// document, and it fetches the traces' values itself, as the document does.
import { useEffect } from "react";
import { emitTo } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { initializeTheme } from "./lib/theme";
import { refetchTraces, setTimeA, timeA, useS } from "./store";
import type { PlotState } from "./store";
import { Waveform } from "./Waveform";

export function PlotWindow({ parent }: { parent: string }) {
  useEffect(() => {
    initializeTheme();
    const me = getCurrentWindow().label;
    // (sent to this window: not another document's plot window's)
    const un = getCurrentWebviewWindow().listen<PlotState>("plot:state", ({ payload: p }) => {
      const s = useS.getState();
      // (the same traces of the same run: their values as fetched here, not anew)
      const same = s.sim?.run?.id === p.sim?.run?.id && s.traces.map((t) => t.expr).join("\n") === p.traces.map((t) => t.expr).join("\n");
      useS.setState({ sim: p.sim, mo: p.mo, ...(!same && { traces: p.traces.map((t) => ({ ...t, data: undefined })) }) });
      if (!same) void refetchTraces();
    });
    // (the time cursor, A, one with the document's: its diagram, faceplates and 3D view show the run then)
    // (the document's is the cursor: one set here is numbered; an answer to an older one, while one of
    // these is not yet taken, is not taken over it: a drag here does not jump back to its echoes)
    // (an epoch anew, the run's state changed there and cleared it: taken whatever was sent from here)
    // (none sent before the document's first: its epoch is not known till then, one sent in another lost)
    let a = timeA(useS.getState().plot), seq = 0, epoch = 0, heard = false;
    const cursor = getCurrentWebviewWindow().listen<{ t: number | null; ack: number; epoch: number }>("plot:cursor", ({ payload: p }) => {
      if (!heard || p.epoch !== epoch) (heard = true), (epoch = p.epoch), (seq = p.ack);
      if (p.ack >= seq) (a = p.t), setTimeA(p.t);
    });
    // (the store as it is now, not the state handed over: see usePick)
    const moved = useS.subscribe(() => ((s) => heard && timeA(s.plot) !== a && ((a = timeA(s.plot)), void emitTo(parent, "plot:cursor", { t: a, seq: ++seq, epoch })))(useS.getState()));
    // (the document's state asked for, once this window hears it; closed, the document shows its plot again)
    void Promise.all([un, cursor]).then(() => emitTo(parent, "plot:hello", me));
    const closing = getCurrentWindow().onCloseRequested(() => void emitTo(parent, "plot:closed", me));
    return () => {
      void un.then((f) => f());
      void cursor.then((f) => f());
      moved();
      void closing.then((f) => f());
    };
  }, [parent]);
  return (
    <div className="flex h-screen flex-col bg-surface-panel text-text">
      <Waveform />
    </div>
  );
}
