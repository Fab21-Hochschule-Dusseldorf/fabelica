// A new MCU block from the library: the entry in Fabelica.Electronics, its name asked, its files
// written beside the diagram, the block placed; a second one offered as Pico2; the quick search
// finds the entry; an unsaved diagram is told to be saved first.
export default async function (app) {
  const until = async (f, ms = 30000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const log = (m) => app.invoke("scene_log", { message: m });
  const NEW = "Fabelica.Electronics.Pico 2 (new MCU block)";
  await app.example("TankWithPlc.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design" });
  await app.settle(800);
  const want = {};
  const dialogTitle = () => document.querySelector("dialog[open] h2, dialog[open] [class*=title]")?.textContent ?? document.querySelector("dialog[open]")?.textContent?.slice(0, 40) ?? "";
  const nameField = () => [...document.querySelectorAll("dialog[open] label")].find((l) => l.querySelector(":scope > span")?.textContent?.trim() === "Name")?.querySelector("input");
  // (the entry in the library panel's tree)
  want.entry = await until(() => [...document.querySelectorAll("[role=tree][aria-label=Library] [title]")].some((e) => e.getAttribute("title").startsWith(NEW)), 20000);
  const row = [...document.querySelectorAll("[role=tree][aria-label=Library] [title]")].find((e) => e.getAttribute("title").startsWith(NEW));
  row?.scrollIntoView({ block: "center" });
  [...(row?.querySelectorAll("button") ?? [])].pop()?.click();
  want.dialog = await until(() => /New MCU Block/.test(document.querySelector("dialog[open]")?.textContent ?? ""), 5000);
  want.offered = await until(() => nameField()?.value === "Pico", 10000);
  await app.shot("1-dialog");
  await app.ok();
  want.placing = await until(() => app.useS.getState().tool.k === "place" && app.useS.getState().tool.item?.sym === "Pico", 10000);
  // (put down at an empty spot)
  const g = document.querySelector("svg g[data-world]"), svg = g.ownerSVGElement, r = svg.getBoundingClientRect(), m = g.getScreenCTM().inverse();
  const toW = (x, y) => { const p = new DOMPoint(x, y).matrixTransform(m); return [p.x, p.y]; };
  const pts = app.useS.getState().items.flatMap((it) => (it.t === "sym" ? [[it.x, it.y]] : []));
  let spot = null;
  for (let fy = 0.3; fy < 0.8 && !spot; fy += 0.08) for (let fx = 0.2; fx < 0.8 && !spot; fx += 0.06) {
    const w = toW(r.left + fx * r.width, r.top + fy * r.height);
    if (pts.every(([x, y]) => Math.hypot(x - w[0], y - w[1]) > 260)) spot = w;
  }
  const n0 = app.useS.getState().items.length;
  await app.click(spot);
  want.placed = await until(() => app.useS.getState().items.length === n0 + 1 && app.useS.getState().items[n0].sym === "Pico", 10000);
  const path = app.useS.getState().path, dir = path.slice(0, path.lastIndexOf("/"));
  const cfg = await app.invoke("mcu_config", { dir, class: "Pico" }).catch((e) => String(e));
  want.files = cfg?.program === "pico/main.py" && cfg?.board === "Pico 2";
  app.useS.setState({ sel: [n0], tool: { k: "select" } });
  await app.settle(800);
  want.properties = await until(() => /Pico\.mcu\.json/.test(document.body.textContent ?? ""), 10000);
  // (a second: Pico2 offered, the folder's Pico taken)
  await app.invoke("scene_log", { message: "second" });
  app.useS.setState({ dialog: { k: "new-mcu" } });
  want.second = await until(() => nameField()?.value === "Pico2", 10000);
  const taken = (await (async () => { typeIntoName("Pico"); await app.ok(); return until(() => /Pico\.mcu\.json is in this folder already/.test(document.querySelector("dialog[open]")?.textContent ?? ""), 5000); })());
  want.taken = taken;
  app.useS.setState({ dialog: null });
  await app.settle(300);
  // (the quick search finds it, and opens its dialog)
  await app.doubleClick(toW(r.left + 0.5 * r.width, r.top + 0.15 * r.height));
  await until(() => !!document.querySelector("[aria-label='Quick insert']"), 5000);
  await app.type("input[aria-label='Find a component']", "pico 2");
  await app.settle(500);
  want.quickFinds = [...document.querySelectorAll("[aria-label='Quick insert'] [role=option]")].some((o) => /new MCU block/.test(o.textContent ?? ""));
  const opts = [...document.querySelectorAll("[aria-label='Quick insert'] [role=option]")];
  await log(`QUICK ${opts.map((o) => o.textContent).join(" | ").slice(0, 300)}`);
  const hit = opts.find((o) => /new MCU block/.test(o.textContent ?? ""));
  hit?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
  hit?.click();
  want.quickDialog = await until(() => app.useS.getState().dialog?.k === "new-mcu", 5000);
  app.useS.setState({ dialog: null });
  // (an unsaved diagram: saved first)
  await app.load([]);
  app.useS.setState({ path: null });
  app.useS.setState({ dialog: { k: "new-mcu" } });
  want.unsaved = await until(() => /Save the diagram first/.test(document.querySelector("dialog[open]")?.textContent ?? ""), 5000);
  app.useS.setState({ dialog: null });
  await log(`NEWMCU ${JSON.stringify(want)} cfg=${JSON.stringify(cfg)}`);
  const bad = Object.entries(want).filter(([, ok]) => !ok).map(([k]) => k);
  if (bad.length) throw new Error("new MCU checks failed: " + bad.join(","));

  function typeIntoName(v) {
    const f = nameField();
    f.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(f, v);
    f.dispatchEvent(new Event("input", { bubbles: true }));
  }
}
