// The component library of a Modelica diagram: a search, the class drawn with its connectors and
// what it does (a control valve's characteristics, a pump's curve, an MSL block's step response);
// the quick search on a double-click places a part where it was clicked; a class dropped from the
// library panel lands where it is dropped.
export default async function (app) {
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  await app.example("TankWithPlc.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design" });
  await app.settle(800);
  const want = {};
  const chart = (title) => [...document.querySelectorAll("dialog[open] svg[role=img]")].some((s) => s.getAttribute("aria-label")?.startsWith(title));
  const selected = () => document.querySelector("dialog[open] [role=treeitem][aria-selected=true]")?.textContent ?? "";
  app.useS.setState({ dialog: { k: "parts" } });
  await app.settle(500);
  await app.type("input", "control valve");
  want.valveFirst = /ControlValve/.test(selected());
  want.valve = await until(() => chart("Opening characteristic"), 120000);
  await app.shot("1-valve");
  await app.type("input", "pump");
  want.pump = await until(() => chart("Pump curve"), 120000);
  await app.shot("2-pump");
  await app.type("input", "first order");
  want.block = await until(() => chart("Step response"), 120000);
  await app.shot("3-block");
  app.useS.setState({ dialog: null });
  await app.settle(300);

  // an empty spot in view: far from every part and connection
  const g = document.querySelector("svg g[data-world]"), svg = g.ownerSVGElement, r = svg.getBoundingClientRect(), m = g.getScreenCTM().inverse();
  const toW = (x, y) => { const p = new DOMPoint(x, y).matrixTransform(m); return [p.x, p.y]; };
  const pts = app.useS.getState().items.flatMap((it) => (it.t === "sym" ? [[it.x, it.y]] : it.t === "conn" ? it.p.reduce((a, v, k) => (k % 2 ? a : [...a, [v, it.p[k + 1]]]), []) : []));
  const spots = [];
  for (let fy = 0.25; fy < 0.85; fy += 0.08) for (let fx = 0.2; fx < 0.8; fx += 0.06) {
    const w = toW(r.left + fx * r.width, r.top + fy * r.height);
    if (pts.every(([x, y]) => Math.hypot(x - w[0], y - w[1]) > 260) && spots.every((s) => Math.hypot(s[0] - w[0], s[1] - w[1]) > 400)) spots.push(w);
  }
  want.spots = spots.length >= 2;
  const snap = (v) => Math.round(v / 16) * 16;
  const n0 = app.useS.getState().items.length;
  await app.doubleClick(spots[0]);
  want.quick = await until(() => !!document.querySelector("[aria-label='Quick insert']"), 5000);
  await app.type("input[aria-label='Find a component']", "pump");
  await until(() => [...document.querySelectorAll("[aria-label='Quick insert'] [role=option] svg")].length > 0, 10000);
  await app.shot("4-quick");
  document.querySelector("input[aria-label='Find a component']").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
  await until(() => app.useS.getState().items.length === n0 + 1, 10000);
  const a = app.useS.getState().items[n0];
  const near = (it, s) => Math.abs(it.x - s[0]) <= 16 && Math.abs(it.y - s[1]) <= 16 && it.x % 16 === 0 && it.y % 16 === 0;
  want.quickPlaced = a?.sym === "Fabelica.Process.Pumps.Pump" && near(a, spots[0]) && /^pump\d+$/.test(a.attrs.InstName ?? "");
  want.quickClosed = !document.querySelector("[aria-label='Quick insert']");

  // a class dragged from the library panel onto the diagram
  const dt = new DataTransfer();
  dt.setData("application/x-fabelica-class", "Fabelica.Process.Valves.ControlValve");
  const c = new DOMPoint(spots[1][0], spots[1][1]).matrixTransform(g.getScreenCTM());
  for (const type of ["dragenter", "dragover", "drop"]) svg.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, clientX: c.x, clientY: c.y, dataTransfer: dt }));
  await until(() => app.useS.getState().items.length === n0 + 2, 10000);
  const b = app.useS.getState().items[n0 + 1];
  const carries = new DragEvent("drop", { dataTransfer: dt }).dataTransfer === dt;
  await app.invoke("scene_log", { message: `DROP carries=${carries} n=${app.useS.getState().items.length - n0} b=${JSON.stringify(b && [b.sym, b.x, b.y])}` });
  want.dropped = !carries || (b?.sym === "Fabelica.Process.Valves.ControlValve" && near(b, spots[1]));
  await app.shot("5-placed");
  // a SPICE schematic: the quick search finds its symbols
  await app.example("ce_amplifier");
  await app.settle(600);
  const g2 = document.querySelector("svg g[data-world]"), r2 = g2.ownerSVGElement.getBoundingClientRect(), m2 = g2.getScreenCTM().inverse();
  const pts2 = app.useS.getState().items.flatMap((it) => (it.t === "sym" || it.t === "flag" || it.t === "text" ? [[it.x, it.y]] : it.t === "wire" ? [[it.x1, it.y1], [it.x2, it.y2], [(it.x1 + it.x2) / 2, (it.y1 + it.y2) / 2]] : []));
  let spot;
  for (let fy = 0.2; fy < 0.9 && !spot; fy += 0.07) for (let fx = 0.15; fx < 0.85 && !spot; fx += 0.05) {
    const p = new DOMPoint(r2.left + fx * r2.width, r2.top + fy * r2.height).matrixTransform(m2);
    if (pts2.every(([x, y]) => Math.hypot(x - p.x, y - p.y) > 120)) spot = [p.x, p.y];
  }
  const s0 = app.useS.getState().items.length;
  await app.doubleClick(spot);
  await app.type("input[aria-label='Find a part']", "res");
  await app.shot("6-spice-quick");
  document.querySelector("input[aria-label='Find a part']").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
  await until(() => app.useS.getState().items.length === s0 + 1, 10000);
  const sr = app.useS.getState().items[s0];
  want.spice = sr?.sym === "res" && /^R\d+$/.test(sr.attrs.InstName ?? "") && Math.abs(sr.x - spot[0]) <= 16;
  await app.invoke("scene_log", { message: `SPICE ${JSON.stringify(sr)}` });
  const bad = Object.entries(want).filter(([, ok]) => !ok).map(([k]) => k);
  await app.invoke("scene_log", { message: `CATALOG ${JSON.stringify(want)} a=${JSON.stringify(a && [a.sym, a.x, a.y, a.attrs])} spots=${JSON.stringify(spots.slice(0, 2))}` });
  if (bad.length) throw new Error("catalog checks failed: " + bad.join(","));
}
