#!/usr/bin/env python3
"""The examples against OpenModelica: does another Modelica tool compile the Fabelica library and the
example diagrams, and does it compute what fabelica computes?

For each model: the text fabelica compiles for it (`fabelica --mo-text`: the diagram, its open inputs
given their values), OpenModelica in Docker on that text with the Fabelica library and the MSL
fabelica brings (the model's experiment, its Interval the output grid, dassl at TOL), fabelica's own
run, and both compared at the corpus' sample times (the middle of each of 20 parts of the run): the
diagram's own signals, and every other variable both tools name alike.

    scripts/om-check.py                the examples (examples/*.mo)
    scripts/om-check.py Level Tank     only the models whose name contains one of these
    scripts/om-check.py --json OUT     every model's findings as JSON too (what the lines shorten)
    scripts/om-check.py --unforced     the text without the switches that force signals by hand
    scripts/om-check.py --keep DIR     the work folders kept there (model.mo, run.mos, omc.log, the result)
    scripts/om-check.py --tol 1e-6     OpenModelica's solver tolerance (two runs of it tell its own share of a difference)
    scripts/om-check.py --refine 10    OpenModelica's output grid ten times finer than the model's Interval: its delay()
                                       reads its history off the output grid, and returns a value far too old where a
                                       dead time is shorter than the Interval (IdentTank: 2 s on a grid of 5 s)
    scripts/om-check.py --beside DIR   DIR's files beside each model for OpenModelica's build: the MSL fabelica brings has no
                                       Resources, so a model calling the MSL's C code (Modelica.Blocks.Noise:
                                       ModelicaRandom.h) builds only with that header put there
                                       (scripts/om-beside has its prototypes)
    scripts/om-check.py selftest       the comparison itself

A model's line:
    ok          signals and inner variables agree
    INSIDE      its signals agree, inner variables differ (how many, the worst)
    DIFFERS     signals differ: which, by how much of its scale, from when, and the shift in time
                that would explain it (the other tool's curve passes that value so much earlier or later)
    OM-COMPILE  OpenModelica does not build it (its first error)
    OM-RUN      OpenModelica builds it and its simulation fails
    FABELICA     fabelica does not give its text or does not run it
    FAULT       this script's own fault with the model

What counts as a difference: more than RTOL (a thousandth) of the variable's scale, its span over the
samples of both runs, at least FLOOR (a hundredth) of its largest value (a variable that hardly
moves is not judged on its noise). Both solvers work to a relative 1e-6 of each state a step
(OpenModelica is given TOL = 1e-8 here, to be the reference): a thousandth of what a variable does
over the run is a hundred to a thousand times that, and still below what a plot shows.

FABELICA_BIN: the program (default src-tauri/target/release/fabelica); NGSPICE_LIB as it needs it;
OM_IMAGE: the Docker image (default openmodelica/openmodelica:v1.27.1-minimal).
"""
import argparse, concurrent.futures, csv, json, math, os, re, shutil, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
IMAGE = os.environ.get("OM_IMAGE", "openmodelica/openmodelica:v1.27.1-minimal")
RTOL, FLOOR, TINY, TOL, SAMPLES = 1e-3, 1e-2, 1e-9, 1e-8, 20


def experiment(text):
    """A model's StartTime, StopTime, Interval (as fabelica reads them: 0, 1, a 500th of the run)."""
    m = re.search(r"experiment\(([^)]*)\)", text)
    get = lambda k, d: float(v.group(1)) if m and (v := re.search(k + r"\s*=\s*([0-9.eE+-]+)", m.group(1))) else d
    start, stop = get("StartTime", 0.0), get("StopTime", 1.0)
    return start, stop, get("Interval", (stop - start) / 500)


def fabelica(binary, args, limit):
    """fabelica's JSON for a command line, or (None, what it said)."""
    try:
        p = subprocess.run([binary] + args, capture_output=True, text=True, timeout=limit)
    except subprocess.TimeoutExpired:
        return None, f"no end within {limit:.0f} s"
    try:
        d = json.loads(p.stdout)
    except ValueError:
        d = None
    if p.returncode != 0 or d is None:
        lines = [l for l in p.stderr.splitlines() if l.strip() and "warning" not in l]
        return None, (d or {}).get("error") or (lines[-1] if lines else f"exit {p.returncode}")
    return d, None


def openmodelica(work, tag, model, start, stop, interval, names, limit, tol, refine):
    """OpenModelica's run of work/model.mo: (the result file or None, "compile" or "run" where it
    failed, what it said)."""
    # (the variables wanted only, the protected among them; no rows of its own at events: the grid's)
    pick = "|".join(re.escape(n) for n in names).replace("\\", "\\\\")
    steps = max(1, round((stop - start) / interval)) * refine
    open(os.path.join(work, "run.mos"), "w").write(f"""setModelicaPath("/msl");
if not loadModel(Modelica) then print("##LOAD Modelica\\n" + getErrorString()); exit(1); end if;
if not loadFile("/fabelica/Fabelica/package.mo") then print("##LOAD Fabelica\\n" + getErrorString()); exit(1); end if;
if not loadFile("model.mo") then print("##LOAD model\\n" + getErrorString()); exit(1); end if;
getErrorString();
print("##SIM\\n");
r := simulate({model}, startTime={start!r}, stopTime={stop!r}, numberOfIntervals={steps}, tolerance={tol!r}, method="dassl", fileNamePrefix="om", outputFormat="csv", variableFilter="{pick}", simflags="-emit_protected -noEventEmit");
print("##ERRORS\\n");
getErrorString();
print("##END\\n");
""")
    lib = os.path.join(ROOT, "src-tauri")
    cmd = ["docker", "run", "--rm", "--name", tag, "-v", f"{lib}/msl:/msl:ro", "-v", f"{lib}/modelica:/fabelica:ro", "-v", f"{work}:/work", "-w", "/work", IMAGE, "omc", "run.mos"]
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, timeout=limit).stdout
    except subprocess.TimeoutExpired:
        subprocess.run(["docker", "kill", tag], capture_output=True)
        return None, "run", f"no end within {limit:.0f} s"
    open(os.path.join(work, "omc.log"), "w").write(out)
    # (the record simulate() gives, as omc prints it, and the errors after it)
    part = lambda a, b: out.split(a, 1)[1].split(b, 1)[0].strip() if a in out else ""
    said = (re.search(r'messages = "(.*?)",\n\s*timeFrontend', part("##SIM", "##ERRORS"), re.S) or [""] * 2)[1]
    errors = part("##ERRORS", "##END").strip('"').replace('\\"', '"') or part("##LOAD", "\0") or out[-2000:]
    result = os.path.join(work, "om_res.csv")
    built = "##SIM" in out and "Failed to build model" not in said
    # (a result is one that reached its end: an assertion or a solver that gives up leaves part of one)
    if built and os.path.isfile(result) and "The simulation finished successfully" in said:
        return result, None, said
    lines = [l for l in (said if built else errors).splitlines() if re.search(r"\berror\b|assert|failed|division|\bnan\b", l, re.I) and "Failed to build" not in l]
    # (a C compiler's own error before the build log it stands in)
    lines.sort(key=lambda l: "Error building simulator" in l)
    return None, "run" if built else "compile", "\n".join(lines) or (said if built else errors)


def read_result(path, start, interval, times, own):
    """An OpenModelica result: each variable's values at the instants fabelica's samples are of (its
    first step ending at or after each time), and the whole series of the `own` signals, (time, {name: values})."""
    instants = [start + math.ceil((t - start) / interval - 1e-9) * interval for t in times]
    # ponytail: the first row at or after an instant. OpenModelica leaves a grid row out now and then
    # (after an event, 5 of 67 000 rows over the examples, none at a sample): the next row's values
    # then; to interpolate once one falls on a sample
    with open(path, newline="") as f:
        rows = csv.reader(f)
        head = next(rows)
        whole, at, k, ts = {n: [] for n in own if n in head}, {n: [] for n in head[1:]}, 0, []
        for row in rows:
            if not row:
                continue
            x = [float(v) if v else math.nan for v in row]
            ts.append(x[0])
            for n in whole:
                whole[n].append(x[head.index(n)])
            if k < len(instants) and x[0] >= instants[k] - 1e-9 * max(1.0, abs(instants[k])):
                k += 1
                for n, v in zip(head[1:], x[1:]):
                    at[n].append(v)
    return at, (ts, whole), k


def distance(a, b):
    """How far two series of a variable are apart, sample by sample, in parts of its scale (its span
    over both, at least FLOOR of its largest value). No number on one side only: as far as can be;
    past 1e300 is infinite (one tool's largest number is the other's infinity)."""
    a, b = [[math.copysign(math.inf, x) if abs(x) > 1e300 else x for x in v] for v in (a, b)]
    both = [x for x in a + b if math.isfinite(x)]
    scale = max(max(both) - min(both), FLOOR * max(abs(x) for x in both), TINY) if both else TINY
    return [0.0 if x == y or (x != x and y != y) else max(0.0, abs(x - y) - TINY) / scale if math.isfinite(x) and math.isfinite(y) else math.inf for x, y in zip(a, b)]


def shift(ts, ys, t, value):
    """The least shift in time at which a curve passes `value` (near `t`, within a tenth of its
    length either way): what an event a little earlier or later makes of a sample; None: no such."""
    best = None
    for j in range(len(ts) - 1):
        lo, hi = ys[j], ys[j + 1]
        if min(lo, hi) <= value <= max(lo, hi):
            s = ts[j] + (ts[j + 1] - ts[j]) * ((value - lo) / (hi - lo) if hi != lo else 0.0) - t
            if abs(s) <= (ts[-1] - ts[0]) / 10 and (best is None or abs(s) < abs(best)):
                best = s
    return best


def compare(times, ours, theirs, series, own):
    """fabelica's values against OpenModelica's at the sample times: every variable's distance, and
    what is past RTOL (the signals first, each the worst first)."""
    out = {"distances": {}, "signals": [], "inside": []}
    for n in sorted(set(ours) & set(theirs)):
        d = distance(ours[n], theirs[n])
        out["distances"][n] = None if math.isinf(max(d)) else float(f"{max(d):.3g}")
        if max(d) <= RTOL:
            continue
        i = d.index(max(d))
        f = {"name": n, "parts": out["distances"][n], "from": times[next(k for k, x in enumerate(d) if x > RTOL)], "at": times[i],
             "fabelica": ours[n][i], "openmodelica": theirs[n][i], "samples": sum(x > RTOL for x in d)}
        if n in series[1]:
            f["shift"] = shift(series[0], series[1][n], times[i], ours[n][i])
        out["signals" if n in own else "inside"].append(f)
    for k in ("signals", "inside"):
        out[k].sort(key=lambda f: -(f["parts"] if f["parts"] is not None else math.inf))
    return out


def check(binary, path, corpus, work, a):
    """One model: its outcome and findings."""
    name, t0 = os.path.basename(path)[:-3], time.time()
    out = {"model": name}
    text, err = fabelica(binary, ["--mo-text", path] + (["--unforced"] if a.unforced else []), 120)
    if text is None:
        return dict(out, outcome="FABELICA", said=err)
    start, stop, interval = experiment(open(path).read())
    # (the corpus' times and names; without a reference: a run of its own for them)
    ref = os.path.join(corpus, name + ".json")
    if os.path.isfile(ref):
        ref = json.load(open(ref))
    else:
        ref, err = fabelica(binary, ["--mo-run", path, "--signals", "--digest", "--samples", str(SAMPLES)], a.limit)
        if ref is None:
            return dict(out, outcome="FABELICA", said=err)
    times, own = ref["t"], sorted(ref["values"])
    names = own + sorted(n for n in ref.get("digest", {}) if "__" not in n)  # (not the switches)
    open(os.path.join(work, "model.mo"), "w").write(text["text"])
    if a.beside:
        shutil.copytree(a.beside, work, dirs_exist_ok=True)
    result, where, said = openmodelica(work, f"om-check-{os.getpid()}-{name}", text["model"], start, stop, interval, names, a.limit, a.tol, a.refine)
    out["om_seconds"] = round(time.time() - t0, 1)
    if result is None:
        return dict(out, outcome="OM-COMPILE" if where == "compile" else "OM-RUN", said=said)
    theirs, series, got = read_result(result, start, interval, times, own)
    if got < len(times):
        return dict(out, outcome="OM-RUN", said=f"its result ends before {times[got]} s")
    common = [n for n in names if n in theirs]
    run, err = fabelica(binary, ["--mo-run", path, "--at", ",".join(repr(t) for t in times)] + common, a.limit)
    if run is None:
        return dict(out, outcome="FABELICA", said=err)
    ours = {n: [math.nan if x is None else x for x in v] for n, v in run["values"].items()}
    out.update(compare(times, ours, theirs, series, set(own)))
    # (a signal OpenModelica makes a parameter, an output bound to one, `StateChannel = ModeByLogic`, is not in
    # its result, which holds what varies: told apart, constant all along in fabelica's run, not a difference)
    gone = [n for n in own if n not in theirs]
    constant = [n for n in gone if len(set(ref["values"][n])) == 1]
    out.update(compared=len(common), own=len([n for n in own if n in theirs]), missing=[n for n in gone if n not in constant], constant=constant, seconds=round(time.time() - t0, 1))
    out["outcome"] = "DIFFERS" if out["signals"] or out["missing"] else "INSIDE" if out["inside"] else "ok"
    return out


def line(r):
    """A model's finding in a line."""
    if "said" in r:
        return f"{r['outcome']:10} {r['model']}: " + " | ".join(l.strip() for l in r["said"].splitlines() if l.strip())[:400]
    tell = lambda f: f"{f['name']} {f['fabelica']:.6g} / {f['openmodelica']:.6g} at {f['at']:g} s ({f['parts'] or math.inf:.2g} of its scale, {f['samples']} samples from {f['from']:g} s" + (f", a shift of {f['shift']:g} s" if f.get("shift") is not None else "") + ")"
    worst = max([d for d in r["distances"].values() if d is not None] or [0.0])
    head = f"{r['outcome']:10} {r['model']}: {r['own']} signals, {r['compared'] - r['own']} inner variables, the most {worst:.2g} of its scale" + (f"; {len(r['constant'])} constant signals parameters there" if r.get("constant") else "")
    parts = [f"{n}: not in OpenModelica's result" for n in r["missing"]] + [tell(f) for f in r["signals"][:4]]
    if r["inside"]:
        parts.append(f"{len(r['inside'])} inner variables differ, the worst: " + tell(r["inside"][0]))
    return head + ("; " + "; ".join(parts) if parts else "")


def selftest():
    """The comparison itself: alike within the tolerance, a level off, an event late, a variable that hardly moves."""
    ts = [float(k) for k in range(101)]
    ramp = [min(t, 50.0) for t in ts]
    far = lambda a, b: max(distance(a, b)) > RTOL
    assert not far([1.0, 2.0], [1.0005, 2.0]) and far([1.0, 2.0], [1.0, 2.1])
    assert not far([300.0, 300.0], [300.001, 300.0]) and far([300.0, 300.0], [300.01, 300.0])
    assert not far([0.0, 0.0], [0.0, 5e-10]) and distance([1.0], [math.nan]) == [math.inf] and distance([math.nan, 1.8e308], [math.nan, math.inf]) == [0.0, 0.0]
    assert shift(ts, ramp, 20.0, 23.0) == 3.0 and shift(ts, ramp, 20.0, 18.5) == -1.5 and shift(ts, ramp, 20.0, 60.0) is None and shift(ts, ramp, 20.0, 31.0) is None
    r = compare([10.0, 20.0], {"y": [10.0, 23.0], "a.b": [1.0, 1.0], "c": [5.0, 5.0]}, {"y": [10.0, 20.0], "a.b": [1.0, 2.0], "c": [5.0, 5.0]}, (ts, {"y": ramp}), {"y"})
    assert [(f["name"], f["at"], f["shift"], f["samples"]) for f in r["signals"]] == [("y", 20.0, 3.0, 1)] and [f["name"] for f in r["inside"]] == ["a.b"] and r["distances"]["c"] == 0, r
    assert experiment("annotation(experiment(StopTime = 60, Interval = 0.5));") == (0.0, 60.0, 0.5)
    print("om-check.py: its comparison holds")
    return 0


def main():
    if sys.argv[1:] == ["selftest"]:
        return selftest()
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("names", nargs="*", help="only the models whose name contains one of these")
    ap.add_argument("--models", default=os.path.join(ROOT, "examples"))
    ap.add_argument("--ref", default=os.path.join(ROOT, "tests", "corpus"), help="the corpus' references: their times and variables")
    ap.add_argument("--json", help="every model's findings, written here")
    ap.add_argument("--keep", help="the work folders, kept here")
    ap.add_argument("--unforced", action="store_true", help="the text without the switches that force signals by hand")
    ap.add_argument("--tol", type=float, default=TOL, help="OpenModelica's solver tolerance")
    ap.add_argument("--refine", type=int, default=1, help="OpenModelica's output grid this many times finer than the Interval")
    ap.add_argument("--beside", help="a folder whose files are put beside each model for OpenModelica's build (C headers of the MSL's Resources, which fabelica's MSL leaves out)")
    ap.add_argument("--limit", type=float, default=1200.0, help="seconds a tool has for a model")
    ap.add_argument("-j", type=int, default=3, help="models at once")
    a = ap.parse_args()
    binary = os.environ.get("FABELICA_BIN", os.path.join(ROOT, "src-tauri", "target", "release", "fabelica"))
    models = sorted(f for f in os.listdir(a.models) if f.endswith(".mo") and (not a.names or any(n in f for n in a.names)))
    # (a folder with an index of its examples, examples/: those it lists; a class an example has beside
    # it, BatchAbort's superstate BatchProduction, is no model to run of its own; one with an
    # experiment of its own that the index does not list yet runs all the same)
    index = os.path.join(a.models, "index.json")
    if os.path.isfile(index):
        listed = {e["name"] for t in json.load(open(index)) for e in t["examples"]}
        models = [f for f in models if f[:-3] in listed or "experiment(" in open(os.path.join(a.models, f)).read()]
    # (in the user's folders: Docker mounts them, the system's temporary folder it may not)
    base = os.path.abspath(a.keep) if a.keep else tempfile.mkdtemp(prefix="om-check-", dir=os.path.join(ROOT, "src-tauri", "target") if os.path.isdir(os.path.join(ROOT, "src-tauri", "target")) else None)
    found = []

    def one(f):
        work = os.path.join(base, f[:-3])
        shutil.rmtree(work, ignore_errors=True)
        os.makedirs(work)
        try:
            return check(binary, os.path.join(a.models, f), a.ref, work, a)
        except Exception as e:  # (one model's fault is its own line, not the end of the others)
            return {"model": f[:-3], "outcome": "FAULT", "said": f"om-check.py: {e!r}"}

    with concurrent.futures.ThreadPoolExecutor(a.j) as pool:
        for r in pool.map(one, models):
            found.append(r)
            print(line(r), flush=True)
    if not a.keep:
        shutil.rmtree(base, ignore_errors=True)
    if a.json:
        json.dump(found, open(a.json, "w"), indent=1)
    count = {k: sum(r["outcome"] == k for r in found) for k in ("ok", "INSIDE", "DIFFERS", "OM-COMPILE", "OM-RUN", "FABELICA", "FAULT")}
    print(f"{len(found)} models: " + ", ".join(f"{v} {k}" for k, v in count.items() if v))
    return 0 if count["ok"] + count["INSIDE"] == len(found) else 1


if __name__ == "__main__":
    sys.exit(main())
