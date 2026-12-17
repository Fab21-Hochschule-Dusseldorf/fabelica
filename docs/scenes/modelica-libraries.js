// by name only
// (it asks GitHub for a public library's versions and downloads one: a network, and GitHub's
// hourly limit for clients without a login)
//
// The Modelica Libraries dialog: what comes with fabelica, a library from GitHub added to the
// project at a version, and the diagram's versions recorded as its `uses` annotation.
export default async function (app) {
  const until = async (f, ms = 60000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const text = () => (document.querySelector("dialog[open]")?.textContent ?? "").replace(/\s+/g, " ");
  const want = {};
  await app.example("LevelControl.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design" });
  await app.settle(800);
  app.useS.setState({ dialog: { k: "mo-libraries" } });
  want.listed = await until(() => /Fabelica \d/.test(text()) && /Modelica 4\.1\.0/.test(text()));
  await app.shot("1-libraries");

  await app.press("Add from GitHub…");
  await app.type("input[aria-label=\"A repository of GitHub's\"]", "casella/ScalableTestSuite");
  await app.press("Find its versions");
  want.versions = await until(() => !!document.querySelector("dialog[open] select[aria-label=Version]"), 30000);
  await app.shot("2-versions");
  await app.press("Install");
  want.installed = await until(() => /ScalableTestSuite \d/.test(text()), 120000);
  want.project = app.useS.getState().libraries.some((l) => l.startsWith("github:casella/ScalableTestSuite@"));
  // (its classes' symbols are loaded before the dialog takes the next click: a moment, longer in a dev build)
  const record = () => [...document.querySelectorAll("dialog[open] button")].find((b) => b.textContent.trim().startsWith("Record the loaded versions"));
  want.idle = await until(() => record() && !record().disabled, 120000);
  await app.shot("3-installed");

  await app.press("Record the loaded versions");
  want.recorded = await until(() => /Fabelica \d[\d.]*\s*loaded/.test(text().split("This diagram's versions")[1] ?? ""), 20000);
  await app.shot("4-uses");
  const bad = Object.entries(want).filter(([, ok]) => !ok).map(([k]) => k);
  await app.invoke("scene_log", { message: `LIBRARIES ${JSON.stringify(want)}` });
  if (bad.length) throw new Error("modelica-libraries checks failed: " + bad.join(","));
}
