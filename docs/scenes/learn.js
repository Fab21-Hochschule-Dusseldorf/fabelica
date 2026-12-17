// The Learn tab: the inverted pendulum's learned correction of its swing-up, its weights at 0 (the
// swing-up as designed), trained for a few generations, the result checked against the baseline.
export default async function (app) {
  const until = async (f, ms = 600000) => { for (let i = 0; i < ms / 200 && !f(); i++) await app.sleep(200); return !!f(); };
  const { useLearn } = await import("/src/LearnPanel.tsx");
  const items = await app.invoke("example", { name: "InvertedPendulum.mo" });
  // (its weights taken out: the training starts from the swing-up as it is designed)
  const fresh = items.map((it) => (it.t === "sym" && it.attrs.InstName === "learned" ? { ...it, attrs: { ...it.attrs, Modifiers: "NIn = 6, H1 = 8, H2 = 8, XScale = {0.5, 1, 1, 1, 5, 3}, ResidualMax = if UseLearned then 2 else 0, YMin = -10, YMax = 10, Ts = 0.02" } } : it));
  await app.load(fresh, "InvertedPendulum.mo");
  await app.theme("light");
  app.useS.setState({
    coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", sel: [], panel: "learn",
    learn: {
      block: "learned", episode: 12, step: 0.02,
      cost: [{ variable: "BalanceActive", target: 1, weight: 1 }, { variable: "Energy", target: 0, weight: 0.1 }, { variable: "Position", target: 0, weight: 1 }],
      limits: [{ variable: "Position", min: -0.5, max: 0.5, weight: 100 }],
      success: [{ variable: "BalanceActive", min: 0.5, max: null }],
      starts: [{ name: "plant.pivot.phi", min: 2.94, max: 3.34 }],
      parameters: [{ name: "plant.AmplifierGain", min: 6.75, max: 8.25 }, { name: "plant.CartCoulombFriction", min: 12, max: 18 }],
      scenarios: 8, validation: 8, generations: 8, population: 0, sigma: 0.3, seed: 1,
    },
  });
  await app.settle(800);
  await app.press("Train");
  const done = await until(() => !!useLearn.getState().result || !!useLearn.getState().error);
  await app.settle(600);
  await app.shot("1-trained");
  const s = useLearn.getState();
  if (!done || s.error) throw new Error("learn: " + (s.error || "no result"));
}
