// Linear analysis: TankWithPlc driven in Real time, then linearized where it is, from its inlet valve's
// position to the tank's level; Bode, step, poles, modes, matrices; an analysis point on a signal.
export default async function (app) {
  const st = await import("/src/store/index.ts");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  await app.example("TankWithPlc.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design" });
  await app.settle(800);
  const want = {};
  // (an analysis point: the drive's position to the valve, measured)
  const its = app.useS.getState().items;
  const k = its.findIndex((it) => it.t === "conn" && /v102_ACT\.Y|v102\.Position/.test(`${it.a} ${it.b}`));
  want.conn = k >= 0;
  if (k >= 0) app.useS.setState({ items: its.map((it, j) => (j === k ? { ...it, ap: "in" } : it)) });
  app.useS.setState({ panel: "linear", linear: { runs: [], inputs: ["V101_Y"], outputs: ["tank.level"] } });
  await app.settle(400);
  want.badge = !![...document.querySelectorAll("svg g[aria-label^='analysis point']")].length;
  st.setMoMode("realtime");
  st.setPace(50);
  await app.simulate();
  want.ran = await until(() => app.useS.getState().mo?.t > 60);
  app.useS.setState({ panel: "linear" });
  await app.settle(300);
  await app.press("the run's state now");
  want.linearized = await until(() => app.useS.getState().linear.runs.length === 1, 120000);
  const r = app.useS.getState().linear.runs[0];
  // (the outlet valve's position to the level: a self-regulating tank, a falling level)
  const ch = r?.analysis.channels.find((c) => /v102/.test(r.lin.inputs[c.input]) && r.lin.outputs[c.output] === "tank.level");
  want.channel = !!ch && !ch.none && ch.dc_gain !== null && ch.dc_gain < 0;
  await app.invoke("scene_log", { message: `LIN ${r ? JSON.stringify({ label: r.label, states: r.lin.states.length, inputs: r.lin.inputs, outputs: r.lin.outputs, modes: r.analysis.modes.slice(0, 4).map((m) => [m.re, m.im]), dc: r.analysis.channels.map((c) => c.dc_gain), dx: r.dx, notes: r.analysis.notes }) : document.body.innerText.match(/error.*|no .*/i)}` });
  await st.moStop();
  await app.settle(300);
  await app.shot("1-bode");
  for (const [tab, id] of [["Modes", "4-modes"], ["Matrices", "5-matrices"]]) {
    await app.press(tab);
    await app.shot(id);
  }
  // (the side column hidden: the charts take its room)
  await app.press("Bode");
  document.querySelector("button[aria-label='Hide the side column']").click();
  await app.shot("6-wide");
  document.querySelector("button[aria-label='Show the side column']").click();
  // (in a window of its own; closed, back here with its analysis)
  await app.press("own window");
  want.out = await until(() => app.useS.getState().linearOut, 15000);
  await app.settle(300);
  const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  const w = await WebviewWindow.getByLabel("linear-main");
  want.window = !!w;
  await w?.close();
  want.back = await until(() => !app.useS.getState().linearOut, 15000) && app.useS.getState().linear.runs.length === 1;
  const bad = Object.entries(want).filter(([, ok]) => !ok).map(([k]) => k);
  if (bad.length) throw new Error("linear checks failed: " + bad.join(","));
}
