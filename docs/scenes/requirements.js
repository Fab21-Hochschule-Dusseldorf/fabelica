// How-to "Check what a model is to do": LevelControlRequirements run to its end in Real time, its
// requirement blocks coloured by their verdicts, Problems listing the violated ones; CarPark proven for
// all time in the Requirements tab, its cars free, its blocks marked.
export default async function (app) {
  const st = await import("/src/store/index.ts");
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
  // (the Requirements tab: CarPark's cars free, for all time)
  await app.example("CarPark.mo");
  st.setMoMode("design");
  app.useS.setState({ panel: "requirements", sel: [] });
  await app.settle(800);
  const choose = async (label, value) => {
    const el = document.querySelector(`select[aria-label="${label}"]`);
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(el, value);
    el.dispatchEvent(new Event("change", { bubbles: true }));
    await app.settle();
  };
  await choose("What to prove", "always");
  await choose("CAR_IN: how", "free");
  await choose("CAR_OUT: how", "free");
  await app.press("Prove");
  await until(() => ![...document.querySelectorAll("button")].some((b) => b.textContent.trim() === "Proving …"), 600000, "the proof");
  [...document.querySelectorAll("td")].find((t) => t.textContent.trim().endsWith("countRight")).click();
  await app.settle(400);
  // (the whole diagram again, its six blocks' marks: the row's click brought its block into view)
  app.useS.setState({ fitToken: S().fitToken + 1 });
  await app.settle(800);
  await app.shot("prove");
}
