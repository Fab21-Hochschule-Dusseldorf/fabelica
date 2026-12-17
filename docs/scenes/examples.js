// The manual's Examples (docs/examples/): every Modelica example of the app's list (examples/index.json)
// opened as from the start page, in the design, fitted to the window: docs/img/examples/<name>.png.
export default async function (app) {
  const list = (await app.invoke("examples")).map(([, name]) => name).filter((name) => name.endsWith(".mo"));
  if (!list.length) throw new Error("no Modelica examples listed");
  for (const name of list) {
    await app.example(name);
    await app.theme("light");
    app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null, sel: [] });
    await app.settle(800);
    await app.key(" ");
    await app.shot(name.replace(/\.mo$/, ""));
  }
}
