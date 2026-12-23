import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useS } from "../store";

/** A run's values of `names` (`mo_pick`) at the playback's cursor, else its latest: asked again as the
 *  cursor moves and, while the run goes, every 250 ms. One question at a time, the next once it is
 *  answered (with the cursor then): a playback moving it every 40 ms is not torn down before an answer
 *  comes, and questions do not pile up. `at`: the cursor the values are of. `prefix`: the names are
 *  asked for under it (Open instance: a component's), given back without it. `cmd`: what is asked
 *  (`mo_displays`: the displays' pictures, fabelica#16). */
export function usePick<T = number>(run: number | null, names: string[], going: boolean, prefix = "", cmd = "mo_pick") {
  const [got, setGot] = useState<{ v: Record<string, T>; at: number | null }>({ v: {}, at: null });
  const of = useRef(run);
  useEffect(() => {
    // (another run: not the values of the one before meanwhile; other names, a pause: those kept till answered)
    if (of.current !== run || run == null || !names.length) (of.current = run), setGot({ v: {}, at: null });
    if (run == null || !names.length) return;
    let on = true, asking = false, again = false;
    const get = () => {
      if (asking) return void (again = true);
      asking = true;
      const at = useS.getState().at;
      void invoke<(T | null)[]>(cmd, { run, names: prefix ? names.map((n) => prefix + n) : names, at })
        .then((v) => on && setGot({ v: Object.fromEntries(names.flatMap((n, k) => (v[k] == null ? [] : [[n, v[k]!]]))), at }), () => {})
        .finally(() => ((asking = false), on && again && ((again = false), get())));
    };
    get();
    // (the cursor moved; a paused run's single step: its latest is another. Once for each: a change that
    // notifies twice, the cursor's plot and then its `at`, asks once)
    let at = useS.getState().at, t = useS.getState().mo?.t;
    // (the store as it is now, not the state handed over: a change made in a listener before this one, the cursor's
    // `at`, comes to the later listeners first, then the state from before it)
    const moved = useS.subscribe(() => ((s) => (s.at !== at || (!!s.mo?.paused && s.mo.t !== t)) && ((at = s.at), (t = s.mo?.t), get()))(useS.getState()));
    const every = going ? setInterval(get, 250) : undefined;
    return () => ((on = false), moved(), clearInterval(every));
  }, [run, names, going, prefix, cmd]);
  return got;
}
