// Tutorial "Build a tank system": an empty diagram; a feed, a control valve, a tank, a second
// valve, a sink and the net's medium placed by the quick search (a double-click where each goes);
// connected; the valves' positions set; a run in Simulate, the tank's level plotted.
export default async function (app) {
  const st = await import("/src/store/index.ts"), geom = await import("/src/geom.ts");
  const until = async (f, ms = 30000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  await app.load([{ t: "raw", line: "model Tanks\nend Tanks;\n" }], "Tanks.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null });
  await app.settle(600);
  await app.shot("01-empty");
  const find = "input[aria-label='Find a component']";
  const place = async (at, q, shot) => {
    const n = S().items.length;
    await app.doubleClick(at);
    await app.type(find, q);
    await until(() => document.querySelectorAll("[aria-label='Quick insert'] [role=option] svg").length > 0, 8000);
    if (shot) await app.shot(shot);
    document.querySelector(find).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    if (!(await until(() => S().items.length === n + 1, 8000))) throw new Error(`${q} not placed`);
    await app.settle(200);
  };
  await place([-560, -48], "pressure boundary");
  await place([-304, -48], "control valve", "02-quick");
  await place([0, 0], "storage tank");
  await place([304, 176], "control valve");
  await place([560, 176], "pressure boundary");
  await place([448, 304], "net medium");
  // (the sink turned to face the line: mirrored)
  app.useS.setState({ sel: [S().items.findIndex((it) => it.attrs?.InstName === "pressureBoundary2")] });
  await app.key("e", { ctrlKey: true });
  app.useS.setState({ sel: [] });
  await app.key(" ");
  await app.shot("03-placed");
  // the tank with two ports: one for its feed, one for its outlet
  app.useS.setState({ sel: [S().items.findIndex((it) => it.t === "sym" && it.attrs.InstName === "storageTank1")] });
  await app.settle(300);
  await app.type('input[aria-label="NumberOfPorts"]', "2");
  document.querySelector('input[aria-label="NumberOfPorts"]').dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await app.settle(400);
  await app.shot("04-ports");
  app.useS.setState({ sel: [] });
  // connections: from connector to connector
  const pin = (inst, name) => {
    const it = S().items.find((i) => i.t === "sym" && i.attrs.InstName === inst), def = geom.defOf(S().lib, it);
    const k = geom.instPins(it, def).findIndex((p) => p.name === name);
    if (k < 0) throw new Error(`${inst}.${name}: no such connector (${geom.instPins(it, def).map((p) => p.name)})`);
    return geom.pins(it, def)[k];
  };
  await app.key("w");
  // (each from connector to connector; the outlet's line under the tank: by a corner)
  for (const [a, b, corner] of [[["pressureBoundary1", "A"], ["controlValve1", "A"]], [["controlValve1", "B"], ["storageTank1", "N[2]"]], [["storageTank1", "N[1]"], ["controlValve2", "A"], true], [["controlValve2", "B"], ["pressureBoundary2", "A"]], [["netMedium1", "A"], ["pressureBoundary2", "A"]]]) {
    const [p, q] = [pin(...a), pin(...b)];
    await app.click(p);
    if (corner) await app.click([p[0], q[1]]);
    await app.click(q);
  }
  await app.key("Escape");
  const conns = S().items.filter((it) => it.t === "conn").length;
  if (conns !== 5) throw new Error(`${conns} connections: ${S().items.filter((it) => it.t === "conn").map((c) => `${c.a}-${c.b}`)}`);
  await app.shot("05-connected");
  // the feed at 3 bar (the sink stays at the ambient 1 bar)
  app.useS.setState({ sel: [S().items.findIndex((it) => it.t === "sym" && it.attrs.InstName === "pressureBoundary1")] });
  await app.settle(300);
  await app.type('input[aria-label="Pressure"]', "3");
  document.querySelector('input[aria-label="Pressure"]').dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await app.settle(300);
  await app.shot("06-feed");
  // the feed valve at 60 %, the outlet valve at 40 %
  for (const [v, pos] of [["controlValve1", "60"], ["controlValve2", "40"]]) {
    app.useS.setState({ sel: [S().items.findIndex((it) => it.t === "sym" && it.attrs.InstName === v)] });
    await app.settle(300);
    await app.type('input[aria-label="Input Position"]', pos);
    document.querySelector('input[aria-label="Input Position"]').dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await app.settle(300);
  }
  await app.shot("07-position");
  // the experiment: 600 s; a run in Simulate, the level plotted
  app.useS.setState({ sel: [] });
  await app.settle(300);
  await app.type('input[aria-label="StopTime"]', "600");
  document.querySelector('input[aria-label="StopTime"]').dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await app.settle(400);
  st.setMoMode("simulate");
  await app.simulate();
  if (!(await until(() => S().mo?.done, 60000))) throw new Error("the run did not end: " + (S().sim?.log ?? []).join(" "));
  await app.addTrace("storageTank1.level", "storageTank1.level", "m");
  await app.settle(600);
  await app.shot("08-run");
}
