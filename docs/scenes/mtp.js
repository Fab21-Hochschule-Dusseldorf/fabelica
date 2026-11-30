// How-to "Make a plant a process equipment assembly (MTP)": DosingPEA's File > Export MTP… dialog, at
// first as the coupling has it (fabelica's own server); its export written, read back.
export default async function (app) {
  await app.example("DosingPEA.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { mode: "off", port: 4840, url: "", template: "" }, moMode: "design", panel: null, sel: [] });
  await app.settle(1500);
  app.useS.setState({ dialog: { k: "export-mtp" } });
  await app.settle(800);
  if (![...document.querySelectorAll("input")].some((i) => i.value === "opc.tcp://localhost:4840")) throw new Error("the dialog's endpoint not the coupling's server");
  await app.shot("01-export");
  app.useS.setState({ dialog: null });
  const st = await import("/src/store.ts");
  const files = await st.exportMtp("opc.tcp://localhost:4840", "urn:fabelica:signals", "{instance}.{attribute}", "/tmp/fabelica-docs-mtp");
  if (files.length !== 2 || !files[0].endsWith("DosingPEA.mtp")) throw new Error("files: " + JSON.stringify(files));
}
