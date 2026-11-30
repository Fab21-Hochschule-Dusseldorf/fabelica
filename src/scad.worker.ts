// OpenSCAD in a worker of its own (src/openscad: its official WebAssembly build): a part's file and
// its assignments in, its mesh out (OFF, in its own colors) or what OpenSCAD said.
import OpenSCAD from "./openscad/openscad.js";
import wasmUrl from "./openscad/openscad.wasm?url";

type Part = { id: number; scad: string; defines: string[] };
const scope = self as unknown as { onmessage: (e: MessageEvent<Part>) => void; postMessage(m: unknown): void };
// (compiled once; a module of its own each run: OpenSCAD's main runs once in a module)
let compiled: Promise<WebAssembly.Module> | undefined;
// (one part at a time: a station's parts asked at once are not as many modules alive at once)
let queue: Promise<void> = Promise.resolve();

scope.onmessage = (e) => void (queue = queue.then(() => make(e.data)).catch(() => {}));

async function make({ id, scad, defines }: Part) {
  const said: string[] = [];
  // (its word on every start, of no use here: not in what a part's failure says)
  const say = (s: string) => void (s.startsWith("Could not initialize localization") || said.push(s));
  try {
    // (one that failed: compiled anew next time)
    compiled ??= fetch(wasmUrl).then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`${wasmUrl}: HTTP ${r.status}`)))).then((b) => WebAssembly.compile(b)).catch((x) => ((compiled = undefined), Promise.reject(x)));
    const module = await compiled;
    // (its instantiation failing: said, not waited for forever)
    let broke!: (x: unknown) => void;
    const failed = new Promise<never>((_, reject) => (broke = reject));
    const m = await Promise.race([OpenSCAD({
      noInitialRun: true,
      print: say,
      printErr: say,
      instantiateWasm: (imports, done) => (void WebAssembly.instantiate(module, imports).then((i) => done(i, module), broke), {}),
    }), failed]);
    m.FS.writeFile("/part.scad", scad);
    let code: number;
    try {
      code = m.callMain(["/part.scad", "--backend=manifold", "-o", "/part.off", ...defines.flatMap((d) => ["-D", d])]);
    } catch (x) {
      // (its exit(): the status it ended with; else it broke, a trap, out of memory: what broke it said too)
      const status = (x as { status?: unknown })?.status;
      if (typeof status !== "number") said.push(String(x));
      code = typeof status === "number" ? status : 1;
    }
    // (a part that is nothing for this frame, its parameters: an empty mesh, not a failure)
    const empty = code !== 0 && said.some((s) => s.startsWith("Current top level object is empty"));
    // (a mesh made all the same, its warnings said: a part without what it could not find is not drawn as if whole)
    const warn = said.filter((s) => s.startsWith("WARNING:")).join("\n");
    scope.postMessage(code === 0 ? { id, off: m.FS.readFile("/part.off", { encoding: "utf8" }), ...(warn && { warn }) } : empty ? { id, off: "OFF\n0 0 0\n" } : { id, error: said.join("\n") || `OpenSCAD ended with ${code}` });
  } catch (x) {
    // (its file system's errors are no Error: `{"name":"ErrnoError","errno":44}`, not [object Object])
    // (one JSON cannot write, circular: as a string, not a throw here that leaves the part unanswered)
    const text = (() => { try { return JSON.stringify(x) ?? String(x); } catch { return String(x); } })();
    scope.postMessage({ id, error: [x instanceof Error ? String(x) : text, ...said].join("\n") });
  }
}
