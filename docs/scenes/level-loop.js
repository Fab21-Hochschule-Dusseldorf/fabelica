// Tutorial "Analyze a level control loop": the LevelControl example (a tank's level held by a PI
// controller on its feed valve; a loop analysis point on the controller's output), its set point
// raised in Real time; linearized at its steady state: Bode with its margins, step, modes; the
// controller's gain raised four times, linearized again and compared.
export default async function (app) {
  const st = await import("/src/store/index.ts");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  await app.example("LevelControl.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null, linear: { runs: [], inputs: [], outputs: ["tank.level"] } });
  await app.settle(800);
  await app.key(" ");
  await app.shot("01-loop");
  st.setMoMode("realtime");
  st.setPace(50);
  await app.simulate();
  await until(() => S().mo?.t > 300);
  st.moSet("LIC101_SP", 1.4);
  await until(() => S().mo?.t > 1500, 90000);
  await app.shot("02-setpoint");
  app.useS.setState({ panel: "linear" });
  await app.settle(300);
  await app.press("steady state");
  if (!(await until(() => S().linear.runs.length === 1, 120000))) throw new Error("not linearized");
  await st.moStop();
  await app.settle(400);
  await app.shot("03-bode");
  // (the step: of the plant, from the valve's position to the level)
  const channel = (has) => {
    const sel = document.querySelector("select[aria-label='Channel']"), o = [...sel.options].find((x) => x.text.includes(has));
    sel.value = o.value;
    sel.dispatchEvent(new Event("change", { bubbles: true }));
  };
  channel("→ tank.level");
  await app.settle(300);
  await app.press("Step");
  await app.shot("04-step");
  channel("(L) → lic101.y (L)");
  await app.press("Modes");
  await app.shot("05-modes");
  // the controller's gain four times as high: linearized again, both shown
  app.useS.setState({ items: S().items.map((it) => (it.t === "sym" && it.attrs.InstName === "lic101" ? { ...it, attrs: { ...it.attrs, Modifiers: it.attrs.Modifiers.replace("k = 200", "k = 800") } } : it)) });
  await app.settle(300);
  await app.press("steady state");
  if (!(await until(() => S().linear.runs.length === 2, 120000))) throw new Error("not linearized again");
  await app.press("Bode");
  await app.shot("06-compare");
  const m = S().linear.runs.map((r) => r.analysis.channels.find((c) => c.margins)?.margins);
  await app.invoke("scene_log", { message: `LOOP ${JSON.stringify(m)}` });
}
