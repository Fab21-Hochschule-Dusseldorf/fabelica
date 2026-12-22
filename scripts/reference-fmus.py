#!/usr/bin/env python3
"""The Modelica Association's Reference FMUs as FMU blocks: each co-simulation one placed alone in a
diagram, run headless over its default experiment, its outputs against the result it carries
(extra/org.fmi-standard.fmi-ls-ref/<Model>_out.csv), at the result's times.

    scripts/reference-fmus.py                 the release below, downloaded (checked against its SHA-256)
    scripts/reference-fmus.py Reference-FMUs.zip
    scripts/reference-fmus.py --only Stair

After a change of the FMU blocks (src-tauri/src/modelica/fmu_block.rs) or of the FMU build. The
FMUs bring binaries and are run: their code is the Modelica Association's. FMI 2.0's have no
binary under FMI 2.0's own folder names for an ARM Mac: their sources are compiled there.

FABELICA_BIN: the program (default src-tauri/target/release/fabelica).
"""
import argparse, csv, hashlib, io, json, os, pathlib, re, subprocess, sys, tempfile, urllib.request, zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
URL = "https://github.com/modelica/Reference-FMUs/releases/download/v0.0.42/Reference-FMUs.zip"
SHA256 = "b6b4a195b9c0f6bdd3459cd949cbb35fc21ee2049d6dab4cb7a3ba7da63b1e97"
# (what a block does not run, and why: not counted)
KNOWN = {
    "StateSpace": "its inputs, outputs and parameters are arrays, not in a block",
    "Roberts": "stiff: its co-simulation steps 1e-6 s over 1e8 s, its result a model exchange run's",
}
# (of the largest value of an output; the FMUs' own code on both sides)
TOLERANCE = 1e-9


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("zip", nargs="?", help="Reference-FMUs.zip (default: downloaded)")
    ap.add_argument("--only", action="append", default=[], help="a model's name (more than one: again)")
    a = ap.parse_args()
    binary = os.environ.get("FABELICA_BIN", str(ROOT / "src-tauri/target/release/fabelica"))
    data = pathlib.Path(a.zip).read_bytes() if a.zip else urllib.request.urlopen(URL, timeout=120).read()
    if not a.zip and hashlib.sha256(data).hexdigest() != SHA256:
        sys.exit(f"{URL}: not the release's SHA-256")
    release = zipfile.ZipFile(io.BytesIO(data))
    bad = 0
    with tempfile.TemporaryDirectory(prefix="fabelica-reffmus-") as run:
        for name in sorted(n for n in release.namelist() if re.fullmatch(r"[23]\.0/\w+\.fmu", n)):
            v, m = name[:3], name[4:-4]
            if a.only and m not in a.only:
                continue
            fmu = release.read(name)
            z = zipfile.ZipFile(io.BytesIO(fmu))
            md = z.read("modelDescription.xml").decode()
            ref = f"extra/org.fmi-standard.fmi-ls-ref/{m}_out.csv"
            if m in KNOWN or "<CoSimulation" not in md or ref not in z.namelist():
                print(f"{v} {m:13} not run: {KNOWN.get(m) or ('no co-simulation' if '<CoSimulation' not in md else 'no result')}")
                continue
            rows = list(csv.reader(io.StringIO(z.read(ref).decode())))
            head, rows = rows[0], rows[1:]
            times = [float(r[0]) for r in rows]
            de = re.search(r"<DefaultExperiment([^>]*)", md).group(1)
            get = lambda k, d: float(x.group(1)) if (x := re.search(rf'{k}="([^"]+)"', de)) else d
            step = get("stepSize", min(b - t for t, b in zip(times, times[1:]) if b > t))
            d = pathlib.Path(run, v, m)
            d.mkdir(parents=True)
            (d / f"{m}.fmu").write_bytes(fmu)
            (d / f"T{m}.mo").write_text(f"model T{m}\n  {m} m annotation(Placement(transformation(extent = {{{{-10, -10}}, {{10, 10}}}})));\n"
                                        f"  annotation(experiment(StartTime = {get('startTime', 0.0)}, StopTime = {get('stopTime', times[-1])}, Interval = {step}));\nend T{m};\n")
            p = subprocess.run([binary, "--mo-run", f"T{m}.mo", "--signals", "--at", ",".join(map(repr, times))], cwd=d, capture_output=True, text=True, timeout=600)
            try:
                out = json.loads(p.stdout)
            except ValueError:
                bad += 1
                print(f"{v} {m:13} FAILED: {(p.stderr or p.stdout).strip()[-400:]}")
                continue
            worst, left = [], []
            for k, col in enumerate(head[1:], 1):
                got = out["values"].get(f"spice__m__{col}")
                try:
                    want = [float({"true": 1, "false": 0}.get(r[k], r[k])) for r in rows]
                except ValueError:
                    got = None
                if got is None:
                    left.append(col)
                    continue
                scale = max(1e-12, max(abs(w) for w in want))
                e, i = max((abs(g - w) / scale, i) for i, (g, w) in enumerate(zip(got, want)))
                worst.append((e, f"{col} {e:.0e}" + (f" (at {times[i]:g} s: {got[i]:.9g}, not {want[i]:.9g})" if e > TOLERANCE else "")))
            off = [w for e, w in worst if e > TOLERANCE]
            bad += bool(off) or not worst
            print(f"{v} {m:13} {'DIFFERS ' if off or not worst else 'ok      '}{'; '.join(off) or f'{len(worst)} outputs as the result, at most {max(worst)[0]:.0e}' if worst else 'no output compared'}"
                  + (f" (not compared: {', '.join(left)})" if left else ""))
    print(f"{bad} to look at" if bad else "all as their results")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
