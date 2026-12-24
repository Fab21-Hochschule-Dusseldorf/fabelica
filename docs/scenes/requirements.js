// How-to "Check what a model is to do": LevelControlRequirements run to its end in Real time, its
// requirement blocks coloured by their verdicts, Problems listing the violated ones.
export default async function (app) {
  const st = await import("/src/store.ts");
  const S = () => app.useS.getState();
  const until = async (f, ms, what) => { for (let i = 0; i < ms / 200 && !f(); i++) await app.sleep(200); if (!f()) throw new Error(`timed out: ${what}`); };
  await app.example("LevelControlRequirements.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null, sel: [] });
  await app.settle(800);
  st.setMoMode("realtime");
  st.setPace(300);
  await app.simulate();
  await until(() => S().sim?.run?.aborted === true || (S().mo?.t ?? 0) >= 1799, 120000, "the run's end");
  await app.settle(2000);
  app.useS.setState({ panel: "problems" });
  await app.settle(800);
  await app.shot("verdicts");
}
