// Tutorial "Control a level with a model predictive controller": LevelControl (a PI loop) in Real time,
// its set point raised; linearized at its steady state; the LinearMPC of the channel from the feed
// valve to the level made at the Linear analysis's button and pasted in place of the PI controller;
// the set point raised again; the controller made a subsystem and exported as Structured Text.
export default async function (app) {
  const st = await import("/src/store/index.ts"), geom = await import("/src/geom.ts");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  const log = (m) => app.invoke("scene_log", { message: m });
  // (a run's level each tenth of a second: its highest, and from when it stays within 1 cm of 1.4 m)
  const watch = async (until_t) => {
    const k = S().sim.signals.findIndex((x) => x.name === "LT101_PV");
    let hi = 0, within = null;
    while (S().mo && S().mo.t < until_t) {
      const v = S().mo.values[k], t = S().mo.t;
      if (t > 300) { hi = Math.max(hi, v); within = Math.abs(v - 1.4) <= 0.01 ? (within ?? t) : null; }
      await app.sleep(100);
    }
    return `highest ${hi.toFixed(4)} m, within 1 cm of 1.4 m from ${within?.toFixed(0)} s`;
  };
  const inst = (name) => S().items.find((i) => i.t === "sym" && i.attrs.InstName === name);
  const pin = (name, p) => {
    const it = inst(name), def = geom.defOf(S().lib, it), names = geom.instPins(it, def).map((x) => x.name);
    const k = p == null ? 0 : names.indexOf(p);
    if (k < 0) throw new Error(`${name}.${p}: no such connector (${names})`);
    return geom.pins(it, def)[k];
  };
  // (the example as a file of the scene's folder: Create subsystem writes its model beside it)
  await app.load(await app.invoke("example", { name: "LevelControl.mo" }), "LevelControl.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null, linear: { runs: [], inputs: [], outputs: ["tank.level"] } });
  await app.settle(800);
  await app.key(" ");
  await app.shot("01-loop");
  // the PI loop: the set point raised from 1 m to 1.4 m
  st.setMoMode("realtime");
  st.setPace(50);
  await app.simulate();
  await until(() => S().mo?.t > 300);
  st.moSet("LIC101_SP", 1.4);
  await log("PI " + (await watch(1500)));
  await app.shot("02-pi");
  // linearized where it has settled; the channel from the feed valve to the level; its LinearMPC
  app.useS.setState({ panel: "linear" });
  await app.settle(300);
  await app.press("steady state");
  if (!(await until(() => S().linear.runs.length === 1, 120000))) throw new Error("not linearized");
  await st.moStop();
  const sel = document.querySelector("select[aria-label='Channel']");
  await log("channels " + [...sel.options].map((o) => o.text).join(" | "));
  const o = [...sel.options].find((x) => x.text.includes("(L) → tank.level"));
  sel.value = o.value;
  sel.dispatchEvent(new Event("change", { bubbles: true }));
  await app.settle(300);
  await app.press("Step");
  await app.press("LinearMPC");
  await until(() => document.body.textContent.includes("copied: paste it"), 10000);
  await app.settle(300);
  await app.shot("03-linear");
  // the PI controller out, the LinearMPC pasted in its place and connected (in the design)
  st.setMoMode("design");
  app.useS.setState({ panel: null });
  const pi = inst("lic101"), at = [pi.x, pi.y];
  app.useS.setState({ sel: [S().items.indexOf(pi)] });
  await app.key("Delete");
  await app.settle(200);
  await log("PI gone " + !inst("lic101"));
  const n = S().items.length;
  // (⌘V, the focus off the panel's controls: on the channel's choice it would be typing)
  document.activeElement?.blur();
  await app.key("v", { metaKey: true });
  if (!(await until(() => S().tool.k === "paste", 10000))) throw new Error("⌘V did not paste: " + document.body.textContent.match(/A LinearMPC[^.]*|NotAllowed[^.]*/)?.[0]);
  await app.move(at);
  await app.click(at);
  await app.settle(300);
  await log("pasted " + (S().items.length > n) + " " + (inst("lmpc")?.attrs.Modifiers ?? "none"));
  if (!inst("lmpc")) throw new Error("the LinearMPC was not pasted");
  // (its symbol loaded: its connectors there)
  if (!(await until(() => geom.instPins(inst("lmpc"), geom.defOf(S().lib, inst("lmpc"))).length > 0, 10000))) throw new Error("the LinearMPC's symbol did not load");
  // mirrored: its inputs towards the set point and the level, which come from the right
  app.useS.setState({ sel: [S().items.indexOf(inst("lmpc"))] });
  await app.key("e", { ctrlKey: true });
  await app.settle(300);
  app.useS.setState({ sel: [] });
  await app.key("w");
  for (const [a, b] of [[["LIC101_SP"], ["lmpc", "SP"]], [["lt101", "PV"], ["lmpc", "PV"]], [["lmpc", "Y"], ["v101", "Position"]]]) {
    await app.click(pin(...a));
    await app.click(pin(...b));
  }
  await app.key("Escape");
  // its lines routed (a right-click on the empty diagram: Route all connections)
  await app.rightClick([600, -600]);
  await app.press("Route all connections");
  await app.settle(300);
  // its horizon and cycle: a minute ahead in 2 s steps
  app.useS.setState({ sel: [S().items.indexOf(inst("lmpc"))] });
  await app.settle(400);
  for (const [k, v] of [["Horizon", "60"], ["Ts", "2"]]) {
    await app.type(`input[aria-label="${k}"]`, v);
    document.querySelector(`input[aria-label="${k}"]`).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await app.settle(300);
  }
  await log("lmpc now " + inst("lmpc").attrs.Modifiers);
  await app.key(" ");
  await app.shot("04-placed");
  // the same set point step with the LinearMPC
  app.useS.setState({ sel: [] });
  st.setMoMode("realtime");
  st.setPace(50);
  await app.simulate();
  await until(() => S().mo?.t > 300);
  st.moSet("LIC101_SP", 1.4);
  await log("MPC " + (await watch(1500)));
  await app.shot("05-mpc");
  await st.moStop();
  await log("level at the end " + S().mo?.values?.join(","));
  // the controller made a model of its own, beside the diagram
  st.setMoMode("design");
  app.useS.setState({ sel: [S().items.indexOf(inst("lmpc"))], panel: null });
  await app.settle(300);
  app.useS.setState({ dialog: { k: "subsystem", insts: ["lmpc"] } });
  await app.settle(300);
  await app.fill("Name", "LevelController");
  await app.shot("06-subsystem");
  await app.ok();
  if (!(await until(() => S().items.some((i) => i.t === "sym" && i.sym === "LevelController"), 20000))) throw new Error("no subsystem");
  await app.settle(500);
  // it, opened: what is exported
  const dir = S().path.replace(/\/[^/]*$/, "");
  const [controller] = await app.invoke("open_asc", { path: dir + "/LevelController.mo" });
  await app.load(controller, "LevelController.mo");
  await app.settle(500);
  // (turned as it was in the loop: turned back, its lines routed)
  app.useS.setState({ sel: [S().items.findIndex((i) => i.t === "sym" && i.attrs.InstName === "lmpc")] });
  await app.key("e", { ctrlKey: true });
  app.useS.setState({ sel: [] });
  await app.rightClick([600, -600]);
  await app.press("Route all connections");
  await app.settle(300);
  await app.key(" ");
  await app.shot("07-controller");
  // exported as Structured Text at its cycle of 2 s (the folder's choice a native dialog: the export by hand)
  app.useS.setState({ dialog: { k: "export-code", target: "st" } });
  await app.settle(300);
  await app.fill("Cycle time", "2");
  await app.shot("08-export");
  app.useS.setState({ dialog: null });
  const files = await st.exportCode("st", 2, dir);
  await log("exported " + files.join(", "));
}
