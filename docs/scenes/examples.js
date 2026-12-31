// The manual's Examples (docs/examples/): every Modelica example of the app's list (examples/index.json)
// opened as from the start page, its diagram fitted to the canvas: docs/img/examples/<name>.png, the
// canvas alone. One with requirement blocks proven as its page or its test proves it, the Requirements
// tab after the proof, its blocks marked: docs/img/examples/<name>-proof.png.
// (scope: "run" over the run as given, "free" its inputs free over the run, "always" for all time;
// inputs not named as given)
const PROOFS = {
  LevelControlRequirements: { scope: "run" },
  BatchSequence: { scope: "run" },
  BatchAbort: { scope: "run" },
  DosingPEA: { scope: "run" },
  PumpDryRunProtection: { scope: "run" },
  DutyStandbyPumps: { scope: "run" },
  HeaterTrip2oo3: { scope: "free", free: ["H715_ON", "H715_ACK"] },
  BinLoading: { scope: "always", free: ["ES300", "SF301_START", "SF301_STOP", "BC302_START", "BC302_STOP"] },
  TunnelTraffic: { scope: "always", free: ["CAR_IN", "CAR_OUT"] },
  TwoHandPress: { scope: "always", free: ["HAND_L", "HAND_R", "FOOT"] },
  CarPark: { scope: "always", free: ["CAR_IN", "CAR_OUT"] },
  CarParkSequence: { scope: "always", free: ["CAR_IN", "CAR_OUT"] },
  RoomTemperatureControl: { scope: "always", constant: { SP: [20, 22], TOUT: [-10, -3] }, range: { GAINS: [0, 0.5] } },
  DrainingTank: { scope: "always", range: { QD: [-0.002, 0.002] } },
  DrainingTankAnySetPoint: { scope: "always", constant: { SP: [0.3, 0.7] } },
  LearnedDrainingTank: { scope: "always", range: { QD: [-0.002, 0.002] } },
  DrainingTankLinearMPC: { scope: "always", range: { QD: [-0.002, 0.002] } },
};

export default async function (app) {
  const S = () => app.useS.getState();
  const until = async (f, ms, what) => { for (let i = 0; i < ms / 200 && !f(); i++) await app.sleep(200); if (!f()) throw new Error(`timed out: ${what}`); };
  // (a field of the Requirements tab set as a user sets it)
  const set = async (label, value) => {
    const el = document.querySelector(`[aria-label="${label}"]`);
    if (!el) throw new Error(`no field "${label}"`);
    const select = el instanceof HTMLSelectElement;
    Object.getOwnPropertyDescriptor(select ? HTMLSelectElement.prototype : HTMLInputElement.prototype, "value").set.call(el, String(value));
    el.dispatchEvent(new Event(select ? "change" : "input", { bubbles: true }));
    await app.settle();
  };
  const list = (await app.invoke("examples")).map(([, name]) => name).filter((name) => name.endsWith(".mo"));
  if (!list.length) throw new Error("no Modelica examples listed");
  const missing = Object.keys(PROOFS).filter((p) => !list.includes(`${p}.mo`));
  if (missing.length) throw new Error(`proofs for examples not listed: ${missing.join(", ")}`);
  // (the bottom panel at half the window's height, whatever an earlier scene left: read as it opens, the
  // Requirements tab's summary in view below its inputs)
  try { localStorage.setItem("fabelica.panelShare", "0.5"); } catch { /* (its default then) */ }
  for (const name of list) {
    const id = name.replace(/\.mo$/, "");
    await app.example(name);
    await app.theme("light");
    app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "" }, moMode: "design", panel: null, sel: [] });
    await app.settle(800);
    await app.key(" ");
    // (fitted again once every symbol is there: a library's blocks load later)
    await app.settle(1500);
    app.useS.setState({ fitToken: app.useS.getState().fitToken + 1 });
    await app.settle(600);
    await app.shot(id, true);
    const proof = PROOFS[id];
    if (!proof) continue;
    app.useS.setState({ panel: "requirements", sel: [] });
    await app.settle(800);
    await set("What to prove", proof.scope);
    for (const el of [...document.querySelectorAll('select[aria-label$=": how"]')]) {
      const n = el.getAttribute("aria-label").slice(0, -": how".length);
      const span = proof.range?.[n] ?? proof.constant?.[n];
      await set(`${n}: how`, proof.free?.includes(n) ? "free" : proof.range?.[n] ? "range" : proof.constant?.[n] ? "const" : "given");
      if (span) {
        await set(`${n}: from`, span[0]);
        await set(`${n}: to`, span[1]);
      }
    }
    await app.press("Prove");
    await until(() => ![...document.querySelectorAll("button")].some((b) => b.textContent.trim() === "Proving …"), 2400000, `${id}'s proof`);
    // (the whole diagram, its blocks' marks)
    app.useS.setState({ fitToken: S().fitToken + 1 });
    await app.settle(800);
    await app.shot(`${id}-proof`);
    app.useS.setState({ panel: null });
  }
}
