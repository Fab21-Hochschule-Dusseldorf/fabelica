// Documentation screenshots, dev builds only (scripts/docs-shots.sh). A scene, docs/scenes/<name>.js
// (or another site's, by its absolute path), drives the app as a user would (keys, clicks on the schematic, dialogs) through `api`; each
// shot(id) is a picture of the window, docs/img/<name>/<id>.png. The tutorial pages show them in
// order, and the text after each is what scripts/docs-video.py says over it.
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { addTrace, idle, loadDoc, setPlot, simulate, useS } from "./store";
import { command } from "./commands";
import { checking } from "./problems";
import type { Item } from "./types";

type Pt = [number, number];
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** Two frames drawn: what was just done is on the screen. A window the system draws slowly (covered,
 *  throttled) is waited for; one it does not draw at all (hidden, the screen locked) fails the scene
 *  after a while, rather than give a picture of what was there before. */
const frames = (ms = 20000) => new Promise<void>((done, fail) => {
  // (covered by another window meanwhile, it draws nothing: after 3 s brought to the front)
  const front = setTimeout(() => void getCurrentWindow().setFocus().catch(() => {}), 3000);
  const late = setTimeout(() => fail(new Error(`no frame drawn in ${ms / 1000} s: the window is hidden or the screen locked`)), ms);
  requestAnimationFrame(() => requestAnimationFrame(() => (clearTimeout(late), clearTimeout(front), done())));
});

/** The schematic's world group: schematic points to window points. */
const world = () => document.querySelector<SVGGElement>("svg g[data-world]")!;
function client([x, y]: Pt) {
  return new DOMPoint(x, y).matrixTransform(world().getScreenCTM()!);
}
function pointer(type: string, at: Pt, down: boolean, mods: KeyMods = {}) {
  const p = client(at);
  world().ownerSVGElement!.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, clientX: p.x, clientY: p.y, button: 0, buttons: down ? 1 : 0, pointerId: 1, isPrimary: true, ...mods }));
}
type KeyMods = { metaKey?: boolean; ctrlKey?: boolean; shiftKey?: boolean; altKey?: boolean };

/** Set a field's value as typing would (React sees the input event). */
function typeInto(el: HTMLInputElement | HTMLTextAreaElement, text: string) {
  const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(proto, "value")!.set!.call(el, text);
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

let scene = "", work = "", file = "";

export const api = {
  useS, simulate, addTrace, setPlot, command, sleep, invoke,
  /** The store settled, no run going, and drawn. */
  async settle(ms = 200) {
    await idle();
    await sleep(ms);
    await frames();
  },
  /** A picture of the window: docs/img/<scene>/<id>.png; `canvas`: the diagram's canvas alone, without
   *  its minimap and zoom buttons. */
  async shot(id: string, canvas = false) {
    let hide: HTMLStyleElement | undefined, crop: number[] | undefined;
    if (canvas) {
      hide = document.createElement("style");
      hide.textContent = '[aria-label="Graph minimap"], [aria-label="Graph controls"] { visibility: hidden }';
      document.head.append(hide);
      // (what is drawn, 24 points around, within the canvas where it is not covered: the toolbar lies over
      // its top)
      const svg = world().ownerSVGElement!, r = svg.getBoundingClientRect();
      const mid = r.left + r.width / 2, shown = (y: number) => { const e = document.elementFromPoint(mid, y); return !!e && svg.contains(e); };
      let top = r.top, bottom = r.bottom;
      while (top < bottom && !shown(top + 1)) top += 1;
      while (bottom > top && !shown(bottom - 1)) bottom -= 1;
      const c = { left: r.left, right: r.right, top, bottom };
      // (the legend in where it adds little empty room: within a fifth of the drawing's height of it)
      const drawn = world().getBoundingClientRect(), key = document.querySelector('[aria-label="Connector legend"]')?.getBoundingClientRect();
      const near = !!key && key.width > 0 && Math.max(drawn.top - key.bottom, drawn.left - key.right) < drawn.height / 5;
      const parts = near ? [drawn, key!] : [drawn];
      const x0 = Math.max(c.left, Math.min(...parts.map((r) => r.left)) - 24), y0 = Math.max(c.top, Math.min(...parts.map((r) => r.top)) - 24);
      const x1 = Math.min(c.right, Math.max(...parts.map((r) => r.right)) + 24), y1 = Math.min(c.bottom, Math.max(...parts.map((r) => r.bottom)) + 24);
      crop = [x0, y0, x1 - x0, y1 - y0, window.innerWidth, window.innerHeight];
    }
    try {
      await api.settle(400);
      // (a picture not taken fails the scene: docs-shots.sh names it)
      await invoke("scene_shot", { name: `${scene}/${id}`, crop }).catch((e) => { throw new Error(`picture ${scene}/${id}: ${e}`); });
    } finally {
      hide?.remove();
    }
  },
  /** A key as pressed on the schematic (the page's hotkeys: "r", "Escape", "Enter" with metaKey …). */
  async key(key: string, mods: KeyMods = {}) {
    window.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...mods }));
    await api.settle();
  },
  /** The mouse over schematic point `at` (a part being placed follows it). */
  async move(at: Pt) {
    pointer("pointermove", at, false);
    await api.settle(50);
  },
  /** A click at schematic point `at`: places, draws a wire's corner, selects or probes. */
  async click(at: Pt, mods: KeyMods = {}) {
    pointer("pointermove", at, false, mods);
    pointer("pointerdown", at, true, mods);
    pointer("pointerup", at, false, mods);
    await api.settle();
  },
  /** Press at `from`, drag to `to` and release (a differential probe: wire to wire); `shot`: a
   *  picture before the release, the probes in it. */
  async drag(from: Pt, to: Pt, shot?: string) {
    pointer("pointermove", from, false);
    pointer("pointerdown", from, true);
    pointer("pointermove", to, true);
    if (shot) await api.shot(shot);
    pointer("pointerup", to, false);
    await api.settle();
  },
  async doubleClick(at: Pt) {
    const p = client(at);
    world().ownerSVGElement!.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, clientX: p.x, clientY: p.y }));
    await api.settle();
  },
  async rightClick(at: Pt) {
    const p = client(at);
    world().ownerSVGElement!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: p.x, clientY: p.y, button: 2 }));
    await api.settle();
  },
  /** Types into the field matching `selector` (in the open dialog, if one is). */
  async type(selector: string, text: string) {
    const scope = document.querySelector("dialog[open]") ?? document;
    const el = scope.querySelector<HTMLInputElement>(selector);
    if (!el) throw new Error(`no field ${selector}`);
    el.focus();
    typeInto(el, text);
    await api.settle();
  },
  /** Fills the open dialog's field labelled `label` (a text field, a choice, a box to tick). */
  async fill(label: string, value: string | boolean) {
    const scope = document.querySelector("dialog[open]") ?? document;
    const field = [...scope.querySelectorAll("label")].find((l) => l.querySelector(":scope > span")?.textContent?.trim() === label)?.querySelector<HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement>("input,select,textarea");
    if (!field) throw new Error(`no field ${label}`);
    field.focus();
    if (field instanceof HTMLSelectElement) {
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")!.set!.call(field, value);
      field.dispatchEvent(new Event("change", { bubbles: true }));
    } else if (field instanceof HTMLInputElement && field.type === "checkbox") {
      if (field.checked !== value) field.click();
    } else typeInto(field, String(value));
    await api.settle();
  },
  /** The open dialog's OK (whatever it is called). */
  async ok() {
    document.querySelector<HTMLButtonElement>("dialog[open] button[type=submit]")!.click();
    await api.settle();
  },
  /** Clicks the button (or menu item, tab) whose text is `text`. */
  async press(text: string) {
    const scope = document.querySelector("dialog[open]") ?? document;
    // (exactly that text, else one starting with it: a menu item's hint follows, "Libraries…")
    const all = [...scope.querySelectorAll<HTMLElement>("button,[role=menuitem],[role=tab]")];
    const b = all.find((x) => x.textContent?.trim() === text) ?? all.find((x) => x.textContent?.trim().startsWith(text));
    if (!b) throw new Error(`no button ${text}`);
    b.click();
    await api.settle();
  },
  /** Clicks the element matching `selector` (the plot's canvas, a trace row …) at its fraction (fx, fy). */
  async clickAt(selector: string, fx = 0.5, fy = 0.5) {
    const el = document.querySelector<HTMLElement>(selector);
    if (!el) throw new Error(`no ${selector}`);
    const r = el.getBoundingClientRect(), x = r.left + fx * r.width, y = r.top + fy * r.height;
    for (const type of ["mousedown", "mouseup", "click"]) el.dispatchEvent(new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, detail: 1 }));
    await api.settle();
  },
  /** A right-click on the element matching `selector` (the plot …) at its fraction (fx, fy): its menu. */
  async menuAt(selector: string, fx = 0.5, fy = 0.5) {
    const el = document.querySelector<HTMLElement>(selector);
    if (!el) throw new Error(`no ${selector}`);
    const r = el.getBoundingClientRect();
    el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left + fx * r.width, clientY: r.top + fy * r.height, button: 2 }));
    await api.settle();
  },
  /** A schematic as a document: items, at `name` in the scene's work folder (written there). */
  async load(items: Item[], name?: string) {
    const path = name ? `${work}/${name}` : null;
    if (path) await invoke("save_asc", { path, items });
    await loadDoc(items, path);
    await api.settle(400);
  },
  /** The schematic `name`.asc of the app's examples, or its Modelica diagram `name` (with its `.mo`). */
  async example(name: string) {
    if (/\.mo$/i.test(name)) await invoke("example_dir", { name, dir: work }); // (its SPICE blocks' schematics beside it)
    await api.load(await invoke<Item[]>("example", { name }), /\.mo$/i.test(name) ? name : `${name}.asc`);
  },
  /** Light or dark, as the toolbar's switch. */
  async theme(mode: "light" | "dark") {
    if (!document.documentElement.classList.contains(mode)) window.dispatchEvent(new Event("nomospice:theme"));
    await api.settle();
  },
};

/** Plays the scene this dev build was started for, if any, then ends the app: with 1 if it failed.
 *  `in3d`: the 3D view's window of its own, which plays the scene's part for it, `<name>.3d.js`, if it
 *  has one; the main window's scene ends the app, a failure there too. */
export async function playScene(in3d = false) {
  const s = await invoke<[string, string] | null>("scene");
  if (!s) return;
  // (a scene of another site: its absolute path without .js; its pictures by its name)
  [file, work] = s;
  const part = in3d ? `${file}.3d` : file, url = part.startsWith("/") ? `/@fs${part.split("/").map(encodeURIComponent).join("/")}.js` : `/docs/scenes/${part}.js`;
  // (none for the 3D window, no file of it, the dev server's page in its place: nothing to play there, and
  // nothing done to the window either, not even put in front; one that fails to load fails)
  if (in3d && !(await fetch(url).then((r) => r.ok && /javascript/.test(r.headers.get("content-type") ?? ""), () => false))) return;
  // (the model check by itself: a debug build's takes a minute, which a scene's timing would feel; a scene checks when it asks)
  checking.auto = false;
  scene = file.split("/").pop()!;
  // (synthetic pointers are no real ones: nothing to capture)
  Element.prototype.setPointerCapture = () => {};
  Element.prototype.releasePointerCapture = () => {};
  Element.prototype.hasPointerCapture = () => false;
  await getCurrentWindow().setFocus().catch(() => {});
  let failed = false;
  try {
    await sleep(1500); // (the window's first layout)
    const mod = await import(/* @vite-ignore */ url);
    await mod.default(api);
  } catch (e) {
    failed = true;
    // (WebKit's stack holds the frames alone, not the message)
    await invoke("scene_log", { message: `failed: ${e instanceof Error ? `${e.message}\n${e.stack ?? ""}` : e}` }).catch(() => {});
    // (the window as the scene failed, to look at, where it can be taken)
    await invoke("scene_shot", { name: `${scene}/ERROR${in3d ? "-3d" : ""}` }).catch(() => {});
  }
  if (!in3d || failed) await invoke("scene_done", { failed });
}
