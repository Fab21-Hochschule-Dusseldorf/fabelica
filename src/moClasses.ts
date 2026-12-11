// The Modelica classes a diagram can place, as the library panel, the component library and the
// quick search list them.
import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { dirOf, NEW_MCU, useS } from "./store";
import type { MoClass } from "./catalog";

/** The classes the open diagram can place (not itself), those whose name or description has `q`:
 *  (name, description, kind). */
export function useMoClasses(q: string): MoClass[] {
  const path = useS((s) => s.path), libraries = useS((s) => s.libraries);
  const [all, setAll] = useState<[string, string, string][]>([]);
  // (a model or SPICE block of the folder saved, by any window: listed anew)
  const [saved, setSaved] = useState(0);
  useEffect(() => {
    const off = listen<string>("symbols-changed", ({ payload }) => dirOf(payload) === dirOf(path) && setSaved((n) => n + 1));
    return () => void off.then((f) => f());
  }, [path]);
  useEffect(() => {
    let on = true; // (a slower answer to an older request does not overwrite a newer one)
    void invoke<[string, string, string][]>("mo_classes", { dir: dirOf(path), libraries }).then((all) => on && setAll(all), () => on && setAll([]));
    return () => void (on = false);
  }, [path, libraries, saved]);
  return useMemo(() => {
    const t = q.trim().toLowerCase(), self = (path ?? "").split(/[\\/]/).pop()!.replace(/\.mo$/i, ""); // (the diagram itself: not placed in itself)
    // (and the entry that makes a new MCU block: a Pico 2, its program beside the diagram)
    return [...all, [NEW_MCU, "A Raspberry Pi Pico 2 running a MicroPython program, emulated: a new MCU block, its name asked, <Name>.mcu.json and its program written beside this diagram", "mcu"] as MoClass]
      .filter((c) => c[0] !== self && (!t || c[0].toLowerCase().includes(t) || c[1].toLowerCase().includes(t)));
  }, [all, q, path]);
}

