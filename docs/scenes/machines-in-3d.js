// How-to "Build a machine in 3D": the IndexingStation's rotary table selected in the 3D view, its arrows
// and its Position beside it; the MSL's Fourbar1 with a start fixed once too often, said over its last
// look, the parts that fix a start marked; a run of the station exported as a video, read back and checked.
export default async function (app) {
  const S = () => app.useS.getState();
  const until = async (f, ms, what) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); if (!f()) throw new Error(`timed out: ${what}`); };
  const at = (n) => S().items.findIndex((x) => x.t === "sym" && x.attrs.InstName === n);
  const banner = () => document.querySelector('[role="alert"]')?.textContent ?? "";
  const said = () => document.body.textContent;

  // (set it up: a part picked in the 3D view, its arrows to drag, its Position in numbers)
  await app.example("IndexingStation.mo");
  await app.theme("light");
  app.useS.setState({ moMode: "design", show3d: true, only3d: true });
  await app.settle(8000);
  app.useS.setState({ sel: [at("table")] });
  await until(() => window.scene3dHandles?.tc.object, 30000, "the table's arrows");
  await app.settle(2500);
  await app.shot("01-move");

  // (its start checked: Fourbar1's slider fixed as well, one condition too many)
  const st = await import("/src/store/index.ts");
  let text = await (await fetch("/src-tauri/msl/Modelica%204.1.0/Mechanics/MultiBody/Examples/Loops/Fourbar1.mo")).text();
  text = text.replace(/^within[^;]*;\s*/, "").replace(/\bSI\./g, "Modelica.Units.SI.");
  await app.load(await app.invoke("mo_parse", { text }), "Fourbar1.mo");
  app.useS.setState({ moMode: "design", show3d: true, only3d: true });
  await until(() => !!document.querySelector("canvas"), 120000, "Fourbar1 at its start");
  await app.settle(3000);
  const items = S().items, k = at("j2");
  st.commit(items.map((x, i) => (i === k ? { ...x, attrs: { ...x.attrs, Modifiers: x.attrs.Modifiers.replace(/s\(start\s*=\s*-0\.2\)/, "s(start = 0.5, fixed = true)") } } : x)));
  await until(() => banner().includes("does not run"), 120000, "its start said not to run");
  await app.settle(1500);
  await app.shot("02-start");

  // (a run exported: a video of its first six seconds, written, read back and checked)
  await app.example("IndexingStation.mo");
  app.useS.setState({ moMode: "simulate", show3d: true, only3d: true });
  await app.settle(1000);
  await app.simulate();
  await until(() => S().mo?.done, 240000, "the run");
  await app.settle(4000);
  await window.scene3dExport({ kind: "mp4", from: 0, to: 6, fps: 25, size: "720" }, "/tmp/fabelica-docs-IndexingStation.mp4");
  await until(() => /IndexingStation\.mp4 written/.test(said()), 180000, "the video written");
  if (!/IndexingStation\.mp4 written; checked/.test(said())) throw new Error("the video's check: " + (said().match(/IndexingStation\.mp4 written.{0,200}/)?.[0] ?? "none"));
  await app.settle(800);
  await app.shot("03-export");
}
