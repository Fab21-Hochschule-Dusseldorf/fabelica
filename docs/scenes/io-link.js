// by name only: it needs a pn-device-sim at 127.0.0.1:8199 with an IO-Link master named iolm-1, its
// port 1 the tutorial's sensor and port 2 its valve (docs/tutorial/io-link.md's rig).
// Tutorial "IO-Link devices on a simulated master": IOLinkTank in Real time coupled to the devices'
// channels, the Signals tab naming them.
export default async function (app) {
  const st = await import("/src/store/index.ts");
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  const pn = "http://127.0.0.1:8199"; // (8099 is likely a pn-device-sim of the user's own)
  const ports = await app.invoke("profinet_browse", { url: pn, node: "iolm-1" });
  if (!ports.some((n) => n.id === "iolm-1/p1") || !ports.some((n) => n.id === "iolm-1/p2")) throw new Error("no IO-Link master iolm-1 with ports 1 and 2 at " + pn);
  await app.example("IOLinkTank.mo");
  await app.theme("light");
  const d = (p, ch) => `iolm-1/p${p}:${ch}`;
  app.useS.setState({ coupling: { server: false, client: false, profinet: true, port: 4840, url: "", template: "", pn,
    channels: { Distance: d(1, "1.in.1"), Temperature: d(1, "1.in.0"), Full: d(1, "1.in.2"), Position: d(2, "2.in.0"), Setpoint: d(2, "2.out.0"), Enable: d(2, "2.out.1") } }, panel: null, sel: [] });
  st.setMoMode("realtime");
  st.setPace(10);
  await app.simulate();
  if (!(await until(() => S().mo?.t > 1))) throw new Error("the run did not start: " + JSON.stringify(S().sim?.log?.slice(-5)));
  if (S().sim?.log?.some((l) => l.startsWith("error: PROFINET"))) throw new Error(S().sim.log.find((l) => l.startsWith("error: PROFINET")));
  await until(() => S().mo?.t > 120, 120000);
  app.useS.setState({ panel: "signals" });
  await app.settle(800);
  await app.shot("01-coupled");
  await st.moStop();
}
