// How-to "Run a microcontroller in a diagram", its displays: PicoPendulumDisplay and PicoGreenhouse
// in Real time, the OLED's, the LCD's and the LED strip's pictures on their symbols as the chip draws
// them.
export default async function (app) {
  const st = await import("/src/store/index.ts");
  const S = () => app.useS.getState();
  const until = async (f, ms, what) => { for (let i = 0; i < ms / 200 && !f(); i++) await app.sleep(200); if (!f()) throw new Error(`timed out: ${what}`); };
  for (const [name, shot, pace, t] of [["PicoPendulumDisplay", "oled", 1, 6], ["PicoGreenhouse", "lcd-leds", 50, 2400]]) {
    await app.example(`${name}.mo`);
    await app.theme("light");
    app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null, sel: [] });
    await app.settle(800);
    st.setMoMode("realtime");
    st.setPace(pace);
    await app.simulate();
    await until(() => (S().mo?.t ?? 0) > t, 300000, `${name} at ${t} s`);
    await app.settle(1200);
    await app.shot(shot);
    await st.moStop();
    await app.settle(800);
  }
}
