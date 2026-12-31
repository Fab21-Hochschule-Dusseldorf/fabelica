// How-to "Make a plant a process equipment assembly (MTP)": DosingPEA's File > Export MTP… dialog, at
// first as the coupling has it (fabelica's own server); its export written, read back.
export default async function (app) {
  await app.example("DosingPEA.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null, sel: [] });
  await app.settle(1500);
  app.useS.setState({ dialog: { k: "export-mtp" } });
  await app.settle(800);
  if (![...document.querySelectorAll("input")].some((i) => i.value === "opc.tcp://localhost:4840")) throw new Error("the dialog's endpoint not the coupling's server");
  await app.shot("01-export");
  app.useS.setState({ dialog: null });
  const st = await import("/src/store/index.ts");
  const [files] = await st.exportMtp("opc.tcp://localhost:4840", "urn:fabelica:signals", "{instance}.{attribute}", "/tmp/fabelica-docs-mtp");
  if (files.length !== 4 || !files[0].endsWith("DosingPEA.mtp")) throw new Error("files: " + JSON.stringify(files));
  await virtual(app);
}
// (the same diagram as a virtual PEA: in Real time behind fabelica's server, its MTP attributes in the
// Signals tab, a group of each block, Filling's unfolded; then its operator picture)
export async function virtual(app) {
  const st = await import("/src/store/index.ts");
  const S = () => app.useS.getState();
  app.useS.setState({ coupling: { server: true, client: false, profinet: false, port: 48470, url: "", template: "" }, panel: null, sel: [] });
  st.setMoMode("realtime");
  st.setPace(1);
  await app.simulate();
  for (let i = 0; i < 600 && !(S().mo?.t > 13); i++) await app.sleep(100);
  if (!(S().mo?.t > 13)) throw new Error("the run did not start: " + JSON.stringify(S().sim?.log?.slice(-5)));
  await st.addTrace("Level_V", "Level_V", "m"); // (in Real time a signal: the level as the MTP view Level reports it)
  app.useS.setState({ panel: "signals" });
  await app.settle(800);
  const find = () => [...document.querySelectorAll("button[aria-expanded]")].find((r) => r.textContent?.startsWith("▸ Filling ·"));
  for (let i = 0; i < 50 && !find(); i++) await app.sleep(100); // (the tab drawn with the run's next report)
  const head = find();
  if (!head) throw new Error("no group of Filling's MTP attributes in the Signals tab: " + JSON.stringify([...document.querySelectorAll("button[aria-expanded]")].map((b) => b.textContent).slice(0, 6)));
  head.click();
  await app.settle(800);
  if (![...document.querySelectorAll("td")].some((d) => d.textContent === "ns=2;s=Filling.StateCur")) throw new Error("Filling's attributes not shown with their nodes");
  await app.shot("02-signals");
  // (the operator picture: the plant alone, its values live, as the MTP's picture has it; the drives not drawn)
  st.setPace(20);
  for (let i = 0; i < 600 && !(S().mo?.t > 160); i++) await app.sleep(100);
  app.useS.setState({ panel: null, picture: true });
  await app.settle(2500);
  const labels = [...document.querySelectorAll("svg text")].map((t) => t.textContent);
  if (!labels.includes("tank") || labels.includes("v101_ACT")) throw new Error("not the operator picture: " + JSON.stringify(labels.slice(0, 20)));
  await app.shot("03-picture");
  app.useS.setState({ picture: false });
  await st.moStop();
}
