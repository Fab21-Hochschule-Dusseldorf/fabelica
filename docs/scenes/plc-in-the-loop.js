// by name only: it needs a PLC running the exported TankController (docs/how-to/plc-in-the-loop.md),
// connected to the first station of a pn-device-sim at 127.0.0.1:8099, the PLC started cold.
// How-to "Test an exported controller on a PLC": LevelMPCPlant in Real time, coupled over PROFINET
// (the PLC's analog input channels 0 and 2, its analog output channel 1), its ten minutes' test run
// with the PLC's controller; the plot as the PLC sees it, in mA. Its signals each second go to the
// log (SERIES), to compare with LevelMPC's controller run in fabelica.
//   FABELICA_SCENE_LIMIT=1200 scripts/docs-shots.sh plc-in-the-loop
export default async function (app) {
  const st = await import("/src/store/index.ts");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  const pn = "http://127.0.0.1:8099";
  const station = (await app.invoke("profinet_browse", { url: pn, node: null }))[0]?.id;
  if (!station) throw new Error("no station at " + pn);
  await app.example("LevelMPCPlant.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: true, port: 4840, url: "", template: "", pn,
    channels: { LT201_MA: station + "/3.1.in.0", SP201_MA: station + "/3.1.in.2", V201_MA: station + "/4.1.out.1" } }, panel: null, sel: [] });
  st.setMoMode("realtime");
  st.setPace(1);
  await app.simulate();
  if (!(await until(() => S().mo?.t > 1))) throw new Error("the run did not start: " + JSON.stringify(S().sim?.log?.slice(-5)));
  if (S().sim?.log?.some((l) => l.startsWith("error: PROFINET"))) throw new Error(S().sim.log.find((l) => l.startsWith("error: PROFINET")));
  app.useS.setState({ traces: [] });
  for (const n of ["LT201_MA", "SP201_MA", "V201_MA"]) await st.addTrace(n, n, "mA");
  const names = S().sim.signals.map((s) => s.name);
  const rows = [];
  let last = -1;
  while (S().mo && !S().mo.done && S().mo.t < 720) {
    const t = Math.floor(S().mo.t);
    if (t !== last) {
      rows.push([Math.round(S().mo.t * 10) / 10, ...S().mo.values.map((v) => Math.round(v * 1e4) / 1e4)]);
      last = t;
    }
    await app.sleep(200);
  }
  // (the bottom panel closed: its channels name the station, which is the user's)
  app.useS.setState({ panel: null });
  await app.settle(500);
  await app.shot("1-run");
  await st.moStop();
  await app.invoke("scene_log", { message: "SERIES " + JSON.stringify({ names, rows }) });
}
