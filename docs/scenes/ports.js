// A diagram's design: every part's connectors named, small, beside each (the drive's Run, Speed …,
// a valve's A, B, Position), in the light and the dark theme; not in Real time.
export default async function (app) {
  const st = await import("/src/store/index.ts");
  await app.example("TankWithPlc.mo");
  await app.theme("dark");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design" });
  await app.settle(800);
  const labels = () => [...document.querySelectorAll("svg g[data-world] text")].map((t) => t.textContent.trim());
  const want = { run: labels().includes("Run"), speed: labels().includes("Speed"), y: labels().includes("Y"), position: labels().includes("Position") };
  for (let k = 0; k < 3; k++) await app.clickAt("button[aria-label='Zoom in']");
  await app.settle(200);
  // (pointed at, a part shows all its connectors: each named)
  const act = app.useS.getState().items.find((it) => it.attrs?.InstName === "pump_ACT");
  await app.move([act.x, act.y]);
  for (let k = 0; k < 3; k++) await app.clickAt("button[aria-label='Zoom in']");
  await app.move([act.x, act.y]);
  want.all = ["Run", "Speed", "Dir", "LowSpeed", "TUp", "TDown", "IsRunning", "Y"].every((n) => labels().includes(n));
  await app.shot("1b-hover");
  await app.theme("light");
  await app.settle(200);
  st.setMoMode("realtime");
  await app.settle(600);
  want.notInRealtime = !labels().includes("Run");
  st.setMoMode("design");
  const bad = Object.entries(want).filter(([, ok]) => !ok).map(([k]) => k);
  if (bad.length) throw new Error("ports checks failed: " + bad.join(","));
}
