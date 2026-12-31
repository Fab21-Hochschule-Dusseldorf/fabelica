// Tutorial "Build an inverted pendulum": MSL's MultiBody parts placed and connected, the 3D view at its
// start; a push by hand in Real time and it falls; linearized upright, its state feedback (LQR) made at
// a button, pasted, added to the push; pushed again, it catches itself; a look of its own in OpenSCAD.
export default async function (app) {
  const st = await import("/src/store/index.ts"), geom = await import("/src/geom.ts"), actions = await import("/src/actions.ts");
  const until = async (f, ms = 30000) => { for (let i = 0; i < ms / 100 && !f(); i++) await app.sleep(100); return !!f(); };
  const S = () => app.useS.getState();
  const log = (m) => app.invoke("scene_log", { message: m });
  await app.load([{ t: "raw", line: "model Pendulum\nend Pendulum;\n" }], "Pendulum.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null, show3d: false });
  await app.settle(800);
  // (each part by the quick search, where it goes; of its options the one of that package)
  const find = "input[aria-label='Find a component']";
  const options = () => [...document.querySelectorAll("[aria-label='Quick insert'] [role=option]")].map((o) => o.textContent.replace(/\s+/g, " ").trim()).slice(0, 6);
  const place = async (at, q, want, shot) => {
    const n = S().items.length;
    await app.doubleClick(at);
    await app.type(find, q);
    await until(() => options().length > 0, 8000);
    await app.sleep(400);
    const k = options().findIndex((o) => want.test(o));
    await log(`OPTIONS ${q}: ${k} of ${JSON.stringify(options())}`);
    if (k < 0) throw new Error(`${q}: none of ${JSON.stringify(options())}`);
    for (let i = 0; i < k; i++) document.querySelector(find).dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true, cancelable: true }));
    if (shot) await app.shot(shot);
    document.querySelector(find).dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
    if (!(await until(() => S().items.length === n + 1, 8000))) throw new Error(`${q} not placed: ${options()}`);
    await app.settle(200);
    return S().items[S().items.length - 1].attrs.InstName;
  };
  const index = (inst) => S().items.findIndex((it) => it.t === "sym" && it.attrs.InstName === inst);
  const set = async (inst, field, value) => {
    app.useS.setState({ sel: [index(inst)] });
    await app.settle(300);
    const el = document.querySelector(`input[aria-label="${field}"]`);
    if (!el) throw new Error(`${inst}: no field ${field} (${[...document.querySelectorAll("input[aria-label]")].map((x) => x.getAttribute("aria-label")).join(", ")})`);
    await app.type(`input[aria-label="${field}"]`, value);
    el.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await app.settle(300);
  };
  const pin = (inst, name) => {
    const it = S().items.find((i) => i.t === "sym" && i.attrs.InstName === inst), def = geom.defOf(S().lib, it);
    const k = geom.instPins(it, def).findIndex((p) => p.name === name);
    if (k < 0) throw new Error(`${inst}.${name}: no such connector (${geom.instPins(it, def).map((p) => p.name)})`);
    return geom.pins(it, def)[k];
  };
  const connect = async (pairs) => {
    app.useS.setState({ sel: [] });
    await app.key("w");
    for (const [a, b] of pairs) {
      await app.click(pin(...a));
      await app.click(pin(...b));
    }
    await app.key("Escape");
    await app.key(" ");
  };
  const run = async (t) => {
    st.setMoMode("realtime");
    st.setPace(1);
    await app.simulate();
    if (!(await until(() => S().mo?.t > t, 600000))) throw new Error(`no run: ${(S().sim?.log ?? []).join(" ")} ${document.querySelector("pre")?.textContent ?? ""}`);
  };
  // (a push by hand: its Set field in the Signals panel, `push` that many newtons for a moment)
  const push = async (newtons, ms) => {
    st.moSet("push", newtons);
    await app.sleep(ms);
    st.moSet("push", 0);
  };

  // the parts: the world, a slide along x, the cart on it, a pivot on the cart, the pendulum on the pivot
  const world = await place([-400, 0], "world", /MultiBody$/);
  const slide = await place([-200, 0], "prismatic", /MultiBody\.Joints$/);
  const cart = await place([0, -200], "body", /MultiBody\.Parts$/);
  const pivot = await place([0, 0], "revolute", /MultiBody\.Joints$/);
  const pend = await place([200, 0], "body", /MultiBody\.Parts$/);
  const force = await place([-200, 240], "translational force", /Translational\.Sources$/, "01-quick");
  await log(`NAMES ${JSON.stringify([world, slide, cart, pivot, pend, force])}`);
  app.useS.setState({ sel: [index(world)] });
  await app.key(" ");
  await app.settle(400);
  await app.shot("02-world");

  // what each needs: the slide's axis for the force, the masses, the pendulum's centre of mass 0.5 m up
  await set(slide, "useAxisFlange", "true");
  await set(cart, "m", "1");
  await set(pend, "m", "0.3");
  await set(pend, "r_CM", "{0, 0.5, 0}");
  await connect([[[world, "frame_b"], [slide, "frame_a"]], [[slide, "frame_b"], [cart, "frame_a"]], [[slide, "frame_b"], [pivot, "frame_a"]], [[pivot, "frame_b"], [pend, "frame_a"]], [[force, "flange"], [slide, "axis"]]]);
  await log(`CONNS ${JSON.stringify(S().items.filter((it) => it.t === "conn").map((c) => `${c.a}-${c.b}`))}`);

  // the hand's push: an input of the diagram's own, to the force
  const hand = await place([-560, 288], "real input", /Fabelica\.Interfaces$/);
  await set(hand, "Name", "push");
  await connect([[["push", ""], [force, "f"]]]);
  // the 3D view: its look at its start, before any run
  app.useS.setState({ show3d: true, sel: [] });
  if (!(await until(() => document.querySelectorAll("canvas").length > 0 && !document.body.textContent.includes("Its look at its start…"), 300000))) throw new Error("no look at its start");
  await app.settle(2500);
  await app.shot("03-built");

  // Real time: upright it stands; pushed, it falls
  await run(1);
  await app.addTrace(`${pivot}.phi`, `${pivot}.phi`, "rad");
  app.useS.setState({ panel: "signals" });
  await push(5, 300);
  await until(() => S().mo?.t > 2.4, 60000);
  await app.shot("04-falls");
  await st.moStop();
  await app.settle(500);

  // linearized upright, at its start: the push its input, the angle its output; its state feedback
  st.setMoMode("design");
  app.useS.setState({ panel: "linear", show3d: false });
  await app.settle(500);
  const add = async (label, v) => { await app.type(`input[aria-label="${label}"]`, v); document.querySelector(`input[aria-label="${label}"]`).form.requestSubmit(); await app.settle(200); };
  await add("Add an input", "push");
  await add("Add an output", `${pivot}.phi`);
  await app.press("its start");
  if (!(await until(() => S().linear.runs.length === 1, 300000))) throw new Error(`not linearized: ${document.body.textContent.match(/no [^.]*|error[^.]*/i)?.[0]}`);
  await log(`STATES ${JSON.stringify(S().linear.runs[0].lin.states)}`);
  await app.press("State feedback");
  if (!(await until(() => document.body.textContent.includes("copied: paste it"), 20000))) throw new Error(`no state feedback: ${document.body.textContent.match(/no state feedback[^.]*/)?.[0]}`);
  await log("INFO " + (document.body.textContent.match(/A state feedback[^]*?decays at [^ ]+ 1\/s/)?.[0] ?? "?"));
  await app.press("Poles & zeros");
  await app.settle(600);
  await app.shot("05-linear");

  // pasted, the push added to it: an Add between them and the force
  app.useS.setState({ panel: null });
  document.activeElement?.blur();
  // (the push's line to the force goes: its place the Add's)
  const line = S().items.findIndex((it) => it.t === "conn" && [it.a, it.b].includes(`${force}.f`));
  app.useS.setState({ sel: [line] });
  actions.deleteSelection();
  await app.settle(300);
  const sum = await place([-368, 240], "add", /Blocks\.Math$/);
  await app.key("v", { metaKey: true });
  if (!(await until(() => S().tool.k === "paste", 10000))) throw new Error("⌘V did not paste");
  const at = [-760, 192];
  await app.move(at);
  await app.click(at);
  await app.settle(300);
  const fb = S().items.find((it) => it.t === "sym" && /RealExpression/.test(it.sym));
  await until(() => geom.instPins(fb, geom.defOf(S().lib, fb)).length > 0, 10000);
  await connect([[[fb.attrs.InstName, "y"], [sum, "u1"]], [["push", ""], [sum, "u2"]], [[sum, "y"], [force, "f"]]]);
  await log(`CONNS2 ${JSON.stringify(S().items.filter((it) => it.t === "conn").map((c) => `${c.a}-${c.b}`))}`);
  await app.settle(400);
  await app.key(" ");
  await app.settle(400);
  await app.shot("06-feedback");

  // pushed again, it catches itself: back upright, the cart back where it was
  app.useS.setState({ show3d: true });
  await run(1);
  await app.addTrace(`${pivot}.phi`, `${pivot}.phi`, "rad");
  await app.addTrace(`${slide}.s`, `${slide}.s`, "m");
  app.useS.setState({ panel: "signals" });
  await push(5, 300);
  await until(() => S().mo?.t > 2.6, 60000);
  await app.shot("07-catches");
  await until(() => S().mo?.t > 9, 60000);
  const v = await app.invoke("mo_pick", { run: S().mo.id, names: [`${pivot}.phi`, `${slide}.s`] });
  await log(`STANDS phi=${v[0]} s=${v[1]}`);
  await st.moPause(true);
  await app.settle(500);

  // its look of its own: made in OpenSCAD from MultiBody's, drawn from its file at the next run
  const canvas = [...document.querySelectorAll("canvas")].find((c) => /[yz] up/.test(c.parentElement?.textContent ?? ""));
  const r = canvas.getBoundingClientRect();
  Element.prototype.setPointerCapture = () => {};
  for (const type of ["pointerdown", "pointerup"]) canvas.dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: r.left + 8, clientY: r.bottom - 8, button: 2, buttons: type === "pointerdown" ? 2 : 0, pointerId: 1, pointerType: "mouse" }));
  await app.settle(400);
  await log("MENU " + JSON.stringify([...document.querySelectorAll("[role=menuitem]")].map((b) => b.textContent)));
  [...document.querySelectorAll("[role=menuitem]")].find((b) => b.textContent === "Make its look in OpenSCAD")?.click();
  if (!(await until(() => document.body.textContent.includes("scad made beside"), 20000))) throw new Error(`no look made: ${document.querySelector("pre")?.textContent ?? ""}`);
  await st.moStop();
  await app.settle(500);
  await run(1);
  await app.settle(1500);
  const own = (S().sim?.shapes ?? []).find((x) => x.inst === "");
  await log(`OWN path=${own?.shape.path} error=${own?.shape.error ?? ""}`);
  await st.moPause(true);
  app.useS.setState({ sel: [], only3d: true });
  await app.settle(600);
  await app.press("Iso");
  await app.settle(800);
  await app.shot("08-look");
  app.useS.setState({ only3d: false });
  await log(`TEXT ${JSON.stringify(await app.invoke("mo_text", { items: S().items }).catch((e) => String(e)))}`);
  await st.moStop();
}
