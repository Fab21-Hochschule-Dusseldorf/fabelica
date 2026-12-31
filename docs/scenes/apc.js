// How-to "Run an APC beside a PLC", its test against fabelica: the example ApcTank in Real time,
// fabelica's OPC UA server the PLC's stand-in (port 4840); its APC file, examples/ApcTank.apc,
// started from the APC tab (what Start an APC file… does after its file dialog); the tab, its
// operator station, once the APC has brought the level to its set point.
export default async function (app) {
  const st = await import("/src/store/index.ts");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  const log = (m) => app.invoke("scene_log", { message: m });
  // (the example saved in the scene's work folder, its APC file beside it: scripts/docs-shots.sh puts it there)
  await app.example("ApcTank.mo");
  const apc = S().path.replace(/[^/]*$/, "ApcTank.apc");
  await app.theme("light");
  app.useS.setState({ coupling: { server: true, client: false, profinet: false, port: 4840, url: "", template: "" }, panel: null, sel: [] });
  st.setMoMode("realtime");
  st.setPace(1);
  await app.simulate();
  if (!(await until(() => S().mo?.t > 1))) throw new Error("the run did not start");
  app.useS.setState({ panel: "apc" });
  await app.settle(500);
  await app.invoke("apc_start", { path: apc });
  if (!(await until(() => document.body.textContent.includes("Disconnect"), 30000))) throw new Error("not connected: " + document.body.textContent.slice(-400));
  const k = S().sim.signals.findIndex((x) => x.name === "LT201_PV");
  for (let i = 0; i < 24; i++) {
    await app.sleep(10000);
    await log(`t ${S().mo.t.toFixed(0)} s, level ${S().mo.values[k].toFixed(4)} m`);
  }
  await app.shot("01-operator");
  await app.press("Stop the APC");
  if (!(await until(() => document.body.textContent.includes("has ended"), 10000))) throw new Error("the APC did not stop");
  await st.moStop();
}
