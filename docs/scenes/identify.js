// by name only (the fit of the examples' tank takes minutes in a debug build: FABELICA_SCENE_LIMIT=1800)
// How-to "Estimate a diagram's parameters from measured data": IdentTankTwin run in Simulate, its
// run saved as CSV; IdentTank, its marks (≈) and the feed valve's Properties; the data loaded (what
// Load CSV… does after its file dialog) and fitted: the Identification tab's result.
export default async function (app) {
  const st = await import("/src/store/index.ts"), ident = await import("/src/IdentPanel.tsx");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  const log = (m) => app.invoke("scene_log", { message: m });
  await app.example("IdentTankTwin.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, panel: null, sel: [] });
  st.setMoMode("simulate");
  await app.simulate();
  if (!(await until(() => S().mo?.done, 300000))) throw new Error("the twin did not run");
  const csv = S().path.replace(/[^/]*$/, "twin.csv");
  await app.invoke("ident_save_csv", { id: S().sim.run.id, names: ["V201_POS", "LT201_PV"], path: csv });
  await app.example("IdentTank.mo");
  st.setMoMode("design");
  app.useS.setState({ sel: [S().items.findIndex((i) => i.t === "sym" && i.attrs.InstName === "v201")], panel: null });
  await app.settle(800);
  await app.shot("01-marked");
  // (the tab taller: its result and a curve)
  try { localStorage.setItem("nomospice.panelShare", "0.5"); } catch { /* (its default then) */ }
  app.useS.setState({ sel: [], panel: "ident" });
  await app.settle(600);
  const data = await app.invoke("ident_csv", { path: csv });
  ident.useIdent.setState({ data, map: { V201_POS: "V201_POS", LT201_PV: "LT201_PV" }, atRest: false, fitted: null, error: "" });
  await app.settle(400);
  await app.press("Fit");
  if (!(await until(() => ident.useIdent.getState().fitted || ident.useIdent.getState().error, 1500000))) throw new Error("no fit");
  const f = ident.useIdent.getState();
  if (f.error) throw new Error(f.error);
  await log(`fitted ${f.fitted.names.map((n, k) => `${n} ${f.fitted.values[k].toFixed(3)} ± ${f.fitted.ci[k]?.toFixed(3)}`).join(", ")}; fit ${f.fitted.fit_before[0].toFixed(1)} → ${f.fitted.fit_after[0].toFixed(1)} %, ${f.fitted.runs} runs, ${f.fitted.seconds.toFixed(0)} s`);
  await app.settle(500);
  await app.shot("02-fitted");
}
