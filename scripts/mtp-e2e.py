#!/usr/bin/env python3
"""A virtual PEA run by a POL, end to end: fabelica serves DosingPEA (--mo-serve, its MTP blocks' attributes
on its OPC UA server), its MTP is exported against that server, and Recipol (github.com/rwth-iat/Recipol,
MIT) runs a recipe made from the MTP's ids: Fill to a level, then Drain. Watched from outside meanwhile:
each service is Completed in turn, the tank filled to the level and drained to Draining's DrainLevel.

    scripts/mtp-e2e.py --recipol ~/projects/recipol/Recipol [--fabelica BIN] [--port 48450] [--pace 10]

A real PEA, its logic on a PLC that runs already (its plant simulated meanwhile): only the MTP changes,
pointed at the PLC's OPC UA server, the same recipe run against it:

    scripts/mtp-e2e.py --recipol R --pea opc.tcp://PLC:4840 --model DosingCtl.mo --namespace URI --ids TEMPLATE

A recipe of fabelica's own (a diagram's ServiceSteps, exported as BatchML), run by Recipol against the
diagram served (its recipe left out there: the POL calls):

    scripts/mtp-e2e.py --recipol R --model examples/DosingRecipe.mo --recipe DosingRecipe.batchml.xml --level 1.2

Recipol as its repository has it writes a command without waiting for CommandEn and the PEA's
acknowledgement, and polls without a pause; this takes Recipol with the fixes for both (see #8). It reads
a parameter's value as an integer: the level is a whole number of metres here.
Exit 0: the recipe ran through and the PEA did what it says.
"""
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from xml.etree import ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
args = sys.argv[1:]
def opt(name, default):
    if name in args:
        k = args.index(name)
        return args[k + 1]
    return default
recipol = Path(opt("--recipol", os.environ.get("RECIPOL", ""))).expanduser()
fabelica = opt("--fabelica", str(ROOT / "src-tauri/target/release/fabelica"))
# (a whole number of metres: Recipol reads a parameter's value as an integer)
port, pace, level = int(opt("--port", "48450")), opt("--pace", "10"), float(opt("--level", "1"))
recipe = opt("--recipe", None)
pea, model = opt("--pea", None), Path(opt("--model", str(ROOT / "examples/DosingPEA.mo"))).resolve()
namespace, template = opt("--namespace", "urn:fabelica:signals"), opt("--ids", "{instance}.{attribute}")
if not (recipol / "src/backend/control.py").is_file():
    sys.exit(__doc__)
py = recipol / ".venv/bin/python"
work = Path(tempfile.mkdtemp(prefix="fabelica-mtp-e2e-"))
endpoint = pea or f"opc.tcp://127.0.0.1:{port}/"

# 1. the virtual PEA (none: a real one runs already)
serve = None if pea else subprocess.Popen([fabelica, "--mo-serve", str(model), "--port", str(port), "--pace", pace], stdout=subprocess.PIPE, stderr=open(work / "serve.err", "w"), text=True)
try:
    if serve:
        line = serve.stdout.readline()
        if not line.startswith("{"):
            sys.exit(f"fabelica --mo-serve: {(work / 'serve.err').read_text()[-2000:]}")
        print("served:", json.loads(line)["endpoint"])
    # 2. its MTP, pointed at it
    out = subprocess.run([fabelica, "--mo-export", str(model), "--to", "mtp", "--endpoint", endpoint, "--namespace", namespace, "--ids", template, "--into", str(work)], capture_output=True, text=True)
    if out.returncode:
        sys.exit(f"--to mtp: {out.stderr[-2000:]}")
    aml = (work / f"{model.stem}.aml").read_text(encoding="utf-8")
    ids = dict(re.findall(r'<InternalElement Name="([^"]+)" ID="([^"]+)" RefBaseSystemUnitPath="MTPDataObjectSUCLib/', aml))
    # 3. the recipe: fabelica's, exported as BatchML; else made here: Fill to `level`, then Drain (BatchML, as Recipol reads it: a step's RecipeElementID
    # its procedure's id, a parameter's ID its data assembly's)
    ns = "http://www.mesa.org/xml/B2MML"
    q = lambda t: f"{{{ns}}}{t}"
    ET.register_namespace("", ns)
    def child(p, tag, text=None):
        e = ET.SubElement(p, q(tag))
        e.text = text
        return e
    root = ET.Element(q("BatchInformation"))
    master = child(root, "MasterRecipe")
    child(master, "ID", "FillAndDrain")
    logic = child(master, "ProcedureLogic")
    fill, drain = f"001:{ids['Fill']}", f"002:{ids['Drain']}"
    steps = [("S1", "Init", "Begin", "Init", None), ("S2", fill, "Operation", f"Fill to {level} m", (ids["TargetLevel"], level)), ("S3", drain, "Operation", "Drain", None), ("S4", "End", "End", "End", None)]
    chain = ["S1", "T1", "S2", "T2", "S3", "T3", "S4"]
    for k, (a, b) in enumerate(zip(chain, chain[1:]), 1):
        link = child(logic, "Link")
        child(link, "ID", f"L{k}")
        for side, ref in (("From", a), ("To", b)):
            end = child(link, side + "ID")
            child(end, side + "IDValue", ref)
            child(end, side + "Type", "Step" if ref.startswith("S") else "Transition")
            child(end, "IDScope", "Internal")
        child(link, "LinkType", "ControlLink")
        child(link, "Depiction", "None")
    for sid, ref, _, desc, _ in steps:
        s = child(logic, "Step")
        child(s, "ID", sid)
        child(s, "Description", desc)
        child(s, "RecipeElementID", ref)
        child(s, "RecipeElementVersion", "1.0")
    for k, c in enumerate(["True", f"Step {fill} == Completed", f"Step {drain} == Completed"], 1):
        t = child(logic, "Transition")
        child(t, "ID", f"T{k}")
        child(t, "Condition", c)
    for _, ref, kind, _, par in steps:
        e = child(master, "RecipeElement")
        child(e, "ID", ref)
        child(e, "RecipeElementType", kind)
        if par:
            p = child(e, "Parameter")
            child(p, "ID", par[0])
            child(p, "ParameterType", "ProcessParameter")
            v = child(p, "Value")
            for f, x in (("ValueString", str(par[1])), ("DataInterpretation", "Constant"), ("DataType", "integer"), ("UnitOfMeasure", "m")):
                child(v, f, x)
    ET.indent(root)
    ET.ElementTree(root).write(work / "recipe.xml", encoding="utf-8", xml_declaration=True)
    if recipe:
        (work / "recipe.xml").write_bytes(Path(recipe).read_bytes())
    # 4. Recipol runs it; the PEA watched meanwhile
    watch = subprocess.Popen([py, "-c", WATCH := f'''
import asyncio, time
from asyncua import Client, ua
async def main():
    async with Client("{endpoint}") as c:
        ns = await c.get_namespace_index({namespace!r})
        n = lambda s: c.get_node(ua.NodeId({template!r}.replace("{{instance}}", s.split(".")[0]).replace("{{attribute}}", s.split(".")[1]), ns))
        last = None
        while True:
            now = (await n("Filling.StateCur").read_value(), await n("Draining.StateCur").read_value(), round(await n("Level.V").read_value(), 3))
            if now[:2] != (last or (None, None))[:2]:
                print(*now, flush=True)
            last = now
            await asyncio.sleep(0.2)
asyncio.run(main())
'''], stdout=subprocess.PIPE, text=True)
    run = subprocess.run([py, "-c", f"""
import sys; sys.path.insert(0, {str(recipol)!r})
from src.backend import control
print("result:", control.run_from_files(mtp_files=[{str(work / (model.stem + '.aml'))!r}], recipe_files=[{str(work / 'recipe.xml')!r}], logger=lambda m: print(m, flush=True)))
"""], capture_output=True, text=True, timeout=900)
    time.sleep(1)
    watch.terminate()
    seen = [tuple(float(x) for x in l.split()) for l in watch.communicate()[0].split("\n") if l.strip()]
    (work / "recipol.log").write_text(run.stdout + run.stderr)
    print("Recipol:", run.returncode, (run.stdout.strip().splitlines() or ["(nothing)"])[-1])
    print("seen (Filling.StateCur, Draining.StateCur, level):", seen)
    filled = [s for s in seen if s[0] == 131072]
    drained = [s for s in seen if s[1] == 131072]
    ok = bool(filled) and abs(filled[0][2] - level) < 0.1 and bool(drained) and drained[0][2] < 0.25
    print("OK" if ok else f"FAULT (work folder {work})")
    sys.exit(0 if ok else 1)
finally:
    if serve:
        serve.terminate()
