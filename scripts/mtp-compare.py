#!/usr/bin/env python3
"""Two MTPs side by side, as structure: what each file is (CAEX version, its instance hierarchies, whether it
carries class libraries), the classes its elements are of, and each data assembly class's attributes, in
one and not the other. For checking fabelica's MTP against another tool's, such as MTPPy's examples
(github.com/p2o-lab/MTPPy, manifest_files/*.aml), not for judging which is right: the guideline's edition
decides that.

    scripts/mtp-compare.py OURS.aml|OURS.mtp OTHER.aml|OTHER.mtp

A class path is compared by its last part (`…/AnaServParam`), so that a class filed elsewhere in another
edition's library still meets its counterpart; where the full paths differ, both are said.
"""
import sys
import zipfile
from collections import defaultdict
from defusedxml.ElementTree import fromstring  # (an MTP is outside data)

def load(path):
    data = zipfile.ZipFile(path).read("manifest.aml") if path.endswith(".mtp") else open(path, "rb").read()
    root = fromstring(data)
    ns = root.tag[:root.tag.index("}") + 1] if root.tag.startswith("{") else ""
    q = lambda t: ns + t
    out = {"version": root.get("SchemaVersion"), "ih": [i.get("Name") for i in root.iter(q("InstanceHierarchy"))],
           "libs": [e.tag.replace(ns, "") + " " + (e.get("Name") or "") for e in root if e.tag.endswith("Lib")],
           "paths": defaultdict(int), "attrs": defaultdict(set)}
    for ie in root.iter(q("InternalElement")):
        p = ie.get("RefBaseSystemUnitPath") or ""
        out["paths"][p] += 1
        if "DataAssembly" in p:
            out["attrs"][p.rsplit("/", 1)[-1]] |= {a.get("Name") for a in ie.findall(q("Attribute"))}
    return out

if len(sys.argv) != 3:
    sys.exit(__doc__)
a, b = (load(p) for p in sys.argv[1:])
print(f"CAEX {a['version']} | {b['version']}")
print(f"instance hierarchies: {a['ih']} | {b['ih']}")
print(f"class libraries in the file: {len(a['libs'])} | {len(b['libs'])}")
last = lambda d: {p.rsplit('/', 1)[-1]: p for p in d}
la, lb = last(a["paths"]), last(b["paths"])
print("\nclasses (by their last part):")
for k in sorted(set(la) | set(lb)):
    pa, pb = la.get(k, "-"), lb.get(k, "-")
    print(f"  {k}: " + (pa if pa == pb else f"{pa} | {pb}"))
print("\ndata assemblies' attributes:")
for k in sorted(set(a["attrs"]) & set(b["attrs"])):
    only_a, only_b = sorted(a["attrs"][k] - b["attrs"][k]), sorted(b["attrs"][k] - a["attrs"][k])
    print(f"  {k}: {len(a['attrs'][k] & b['attrs'][k])} alike" + (f"; only in the first: {', '.join(only_a)}" if only_a else "") + (f"; only in the second: {', '.join(only_b)}" if only_b else ""))
for k in sorted(set(a["attrs"]) ^ set(b["attrs"])):
    print(f"  {k}: in {'the first' if k in a['attrs'] else 'the second'} only")
