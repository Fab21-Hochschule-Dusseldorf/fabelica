// The start of a run: while the model compiles, the toolbar says the phase, the seconds so far
// and a bar that goes by the start before.
export default async function (app) {
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 50 && !f(); i++) await app.sleep(50); return !!f(); };
  const { useStart } = await import("/src/store/index.ts");
  const want = {};
  await app.example("LevelControl.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "simulate" });
  await app.settle(800);
  // (as after a start before: the bar has its times to go by; the picture is taken while it compiles)
  localStorage.setItem(`fabelica.start:${app.useS.getState().path}`, JSON.stringify({ read: 300, compile: 2400, build: 500 }));
  const seen = [];
  const off = useStart.subscribe((s) => s.phase && seen[seen.length - 1] !== s.phase && seen.push(s.phase));
  const run = app.simulate();
  want.compiling = await until(() => useStart.getState().phase === "compile", 120000);
  await app.sleep(700);
  want.bar = !!document.querySelector("[role=progressbar][aria-valuenow]") && /Compiling the model/.test(document.querySelector("[role=status]")?.textContent ?? "");
  // (the page is busy with its start: the picture as it is now, not once it is idle)
  await app.invoke("scene_shot", { name: "start-progress/1-compiling" });
  await run;
  off();
  want.order = seen.join(",") === "wait,read,compile,build";
  want.over = useStart.getState().phase === null && !document.querySelector("[role=progressbar]");
  const kept = JSON.parse(localStorage.getItem(`fabelica.start:${app.useS.getState().path}`) ?? "null");
  want.kept = !!kept && kept.compile > 0 && kept.build > 0 && kept.compile !== 2400;
  await app.invoke("scene_log", { message: `START ${JSON.stringify(want)} ${seen.join(",")} ${JSON.stringify(kept)}` });
  const bad = Object.entries(want).filter(([, ok]) => !ok).map(([k]) => k);
  if (bad.length) throw new Error("start-progress checks failed: " + bad.join(","));
}
