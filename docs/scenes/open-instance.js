// How-to "Operate a plant by hand", Look inside a part: BatchAbort in Real time, its superstate
// production opened as an instance while it heats and dwells (the window the scene opens, doc-1).
export default async function (app) {
  const st = await import("/src/store/index.ts");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  await app.example("BatchAbort.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, panel: null });
  st.setMoMode("realtime");
  st.setPace(20);
  await app.simulate();
  await until(() => S().mo?.t > 100);
  await st.openInstance("production", "BatchProduction");
  await until(() => S().mo?.t > 320);
  st.moPause(true);
  await app.sleep(1500);
  await app.invoke("scene_shot", { name: "open-instance/instance", label: "doc-1" });
}
