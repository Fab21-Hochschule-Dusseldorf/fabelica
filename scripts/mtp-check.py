#!/usr/bin/env python3
"""An MTP fabelica wrote, read by another program: Recipol's parser (github.com/rwth-iat/Recipol, MIT,
a POL that runs ISA-88 recipes on PEAs) reads it as it reads any PEA's, and this says what it found.

    RECIPOL=~/projects/recipol/Recipol  $RECIPOL/.venv/bin/python scripts/mtp-check.py DosingPEA.mtp
    scripts/mtp-check.py --recipol DIR [--xsd CAEX_ClassModel_V.3.0.xsd] FILE.aml|FILE.mtp

With --xsd the AML is validated against CAEX 3.0's schema too (xmllint): AutomationML publishes it, in
github.com/AutomationML/AMLEngine2.1 (Samples/WikiSnippets/src); it is not in this repository.

It fails where Recipol finds no service, a service without a procedure, a procedure without its
ProcedureID or its self-completion, an analog or integer procedure parameter without its limits, or no
OPC UA server. (Recipol reads a bare .aml: a .mtp's manifest.aml is unpacked beside it for it.)
Recipol takes each element below a service for a procedure: a configuration parameter, which sheet 4
(9.1.7) puts there, it lists as one; said, not counted.
"""
import os
import sys
import tempfile
import re
import zipfile
from pathlib import Path

args = sys.argv[1:]
recipol = os.environ.get("RECIPOL", "")
if "--recipol" in args:
    k = args.index("--recipol")
    recipol = args[k + 1]
    del args[k:k + 2]
xsd = None
if "--xsd" in args:
    k = args.index("--xsd")
    xsd = args[k + 1]
    del args[k:k + 2]
if not args or not recipol:
    sys.exit(__doc__)
sys.path.insert(0, str(Path(recipol).expanduser()))
from src.backend.mtp_parser import getMtps  # noqa: E402

file = Path(args[0])
if file.suffix == ".mtp":
    with zipfile.ZipFile(file) as z:
        aml = Path(tempfile.mkdtemp()) / (file.stem + ".aml")
        aml.write_bytes(z.read("manifest.aml"))
    file = aml
faults = []
if xsd:
    import subprocess
    out = subprocess.run(["xmllint", "--noout", "--schema", xsd, str(file)], capture_output=True, text=True)
    print("CAEX 3.0 schema:", "valid" if out.returncode == 0 else "INVALID")
    if out.returncode:
        faults.append(out.stderr.strip()[-2000:])
text = file.read_text(encoding="utf-8")
configs = set(re.findall(r'<InternalElement Name="([^"]+)" ID="[^"]*" RefBaseSystemUnitPath="MTPServiceSUCLib/ServiceParameter/ConfigurationParameter"', text))
# (a binary parameter has no limits: the data assembly's class tells)
binary = set(re.findall(r'<InternalElement Name="([^"]+)" ID="[^"]*" RefBaseSystemUnitPath="MTPDataObjectSUCLib/DataAssembly/ServiceElement/ParameterElement/BinServParam"', text))
for pea in getMtps([file]):
    print(f"PEA {pea.name}: OPC UA server {pea.url or '(none)'}, namespace {pea.ns or '(none)'}")
    if not pea.url:
        faults.append("no OPC UA server endpoint")
    if not pea.servs:
        faults.append("no service")
    for s in pea.servs:
        print(f"  service {s.name} ({s.id})")
        if not s.procs:
            faults.append(f"{s.name}: no procedure")
        for p in s.procs:
            if p.name in configs:
                print(f"    configuration parameter {p.name} (NOTE: Recipol lists it as a procedure)")
                continue
            print(f"    procedure {p.name}: ProcedureID {p.procId}, self-completing {p.compl}")
            if p.procId in (None, "", "0") or p.compl is None:
                faults.append(f"{s.name}.{p.name}: ProcedureID or IsSelfCompleting missing")
            for par in p.params:
                kind = (par.ref_base_system_unit_path or "").rsplit("/", 1)[-1]
                print(f"      {kind or 'parameter'} {par.name}: {par.min}..{par.max} {par.unit if par.unit is not None else ''}")
                if kind == "ProcedureParameter" and par.name not in binary and (par.min is None or par.max is None):
                    faults.append(f"{p.name}.{par.name}: its limits missing")
for f in faults:
    print("FAULT", f)
sys.exit(1 if faults else 0)
