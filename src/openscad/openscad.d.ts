// The official WebAssembly build of OpenSCAD (openscad.js, openscad.wasm: OpenSCAD 2026.11-RC0,
// OpenSCAD-2026.11-RC0-WebAssembly-web.zip of github.com/openscad/openscad/releases, sha256
// cd2f27beacc023f81a77ad66500bfca35bdf2a58d3ae9bfeb6b830de3b08ac71): what scad.worker.ts uses of its module.
export interface OpenSCADModule {
  FS: { writeFile(path: string, data: string): void; readFile(path: string, o: { encoding: "utf8" }): string };
  callMain(args: string[]): number;
}
declare const OpenSCAD: (o: {
  noInitialRun: boolean;
  print?: (s: string) => void;
  printErr?: (s: string) => void;
  instantiateWasm?: (imports: WebAssembly.Imports, done: (i: WebAssembly.Instance, m?: WebAssembly.Module) => void) => object;
}) => Promise<OpenSCADModule>;
export default OpenSCAD;
