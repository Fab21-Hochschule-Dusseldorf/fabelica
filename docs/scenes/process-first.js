// Tutorial "Your first process simulation": the TankWithPlc example (a tank with its feed and outlet
// valves, their positioners, a pump, its level measured, coupled to a PLC) in the design, a part's
// properties, a run in Simulate, then in Real time, its outlet valve opened and its feed valve
// throttled by hand.
export default async function (app) {
  const st = await import("/src/store/index.ts");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  await app.example("TankWithPlc.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null });
  await app.settle(800);
  await app.key(" ");
  await app.shot("01-diagram");
  // (a part's properties: the tank's)
  app.useS.setState({ sel: [S().items.findIndex((it) => it.t === "sym" && it.attrs.InstName === "tank")] });
  await app.shot("02-properties");
  app.useS.setState({ sel: [] });
  st.setMoMode("simulate");
  await app.simulate();
  if (!(await until(() => S().mo?.done))) throw new Error("Simulate did not end");
  await app.shot("03-simulate");
  st.setMoMode("realtime");
  st.setPace(10);
  await app.simulate();
  await until(() => S().mo?.t > 40);
  await app.shot("04-realtime");
  // (the outlet valve's set point to 90 %: the level still rises, more slowly; the feed valve's
  // to 50 % as well: it falls)
  st.moSet("V102_Y", 90);
  app.useS.setState({ panel: "signals" });
  await until(() => S().mo?.t > 70);
  st.moSet("V101_Y", 50);
  await until(() => S().mo?.t > 160);
  await app.shot("05-operate");
  await st.moStop();
}
