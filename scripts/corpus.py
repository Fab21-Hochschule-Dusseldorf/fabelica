#!/usr/bin/env python3
"""The regression corpus: every model runs as it ran when its reference was recorded.

Each model's experiment runs headless (`fabelica --mo-run MODEL --signals --digest --samples 20`): its
own signals in the middle of each of 20 parts of the run, and every other variable as its mean over
those (a controller holds its signal whatever changed behind it: its valve tells). `record` keeps them as the reference,
tests/corpus/<Model>.json; `check` runs again and says what differs: a value, a model that no
longer runs or runs on without end, a signal that came or went, more warnings of the compiler. A run
that got slower (twice its time and more) is noted, not counted: the machine's load is in it.

    scripts/corpus.py                 check the examples (examples/*.mo against tests/corpus/)
    scripts/corpus.py record          record what has no reference yet (--force: all anew)
    scripts/corpus.py check Level     only the models whose name contains Level
    scripts/corpus.py --models DIR --ref DIR     another folder of models with its references
    scripts/corpus.py selftest        the comparison itself
    scripts/corpus.py --half-interval each model on half its Interval: its signals are the model's,
                                      not its output grid's (GRID: they are not)
    scripts/corpus.py --repeat 4      each model four times: one whose runs differ among themselves
                                      (UNSTEADY) has a compiler's fault in it, whatever its reference

Before a release, after a sync of the rumoca fork, and after a change of the library: check. A
difference that is meant (a model changed, a block corrected) is recorded anew, the model named, and
its reference's diff reviewed as the change it is.

FABELICA_BIN: the program (default src-tauri/target/release/fabelica); NGSPICE_LIB as it needs it.
"""
import argparse, concurrent.futures, json, math, os, re, shutil, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# (a thousandth of a value, a millionth of a signal's largest; below TINY nothing is told apart: what
# is zero but for rounding)
RTOL, TINY, SAMPLES = 1e-3, 1e-9, 20


def run(binary, model, limit, at=None):
    """One model's run: (result or None, seconds, what went wrong). `at`: its signals at these times
    in place of the corpus' own sampling."""
    t0 = time.time()
    how = ["--at", ",".join(repr(t) for t in at)] if at else ["--digest", "--samples", str(SAMPLES)]
    try:
        p = subprocess.run([binary, "--mo-run", model, "--signals"] + how, capture_output=True, text=True, timeout=limit)
    except subprocess.TimeoutExpired:
        return None, time.time() - t0, f"no end within {limit:.0f} s"
    secs = time.time() - t0
    if p.returncode != 0:
        lines = [l for l in p.stderr.splitlines() if l.strip() and "warning" not in l]
        return None, secs, (lines[-1] if lines else f"exit {p.returncode}")[:300]
    d = json.loads(p.stdout)
    sig = lambda x: None if x is None or not math.isfinite(x) else float(f"{x:.6g}")
    return {"t": [sig(t) for t in d["t"]], "values": {k: [sig(x) for x in v] for k, v in sorted(d["values"].items())},
            "digest": {k: sig(x) for k, x in sorted(d.get("digest", {}).items())},
            "warnings": sum("warning" in l for l in d["log"]), "seconds": round(secs, 1)}, secs, None


def halved(model, into):
    """The model with half its experiment's Interval, written into a folder: its path and the
    Interval it had (none: no Interval)."""
    text = open(model).read()
    m = re.search(r"experiment\(([^)]*)\)", text)
    iv = m and re.search(r"Interval\s*=\s*([0-9.eE+-]+)", m.group(1))
    if not iv:
        return None
    out = os.path.join(into, os.path.basename(model))
    open(out, "w").write(text.replace(m.group(1), m.group(1).replace(iv.group(0), "Interval = %g" % (float(iv.group(1)) / 2))))
    return out, float(iv.group(1))


def recorded_at(ref, interval):
    """The instants a reference's values are of: a run gives the first value recorded at or after
    the time asked for, a step of its Interval. Both grids have these instants."""
    return [min(math.ceil(t / interval - 1e-9) * interval, max(ref["t"]) + interval) for t in ref["t"]]


def grid_differences(ref, now):
    """The signals of a run on half the Interval against the reference: what is off by more than half
    a percent of the signal's largest (a run's values are to be the model's, not its output grid's)."""
    out = [f"{k}: gone" for k in sorted(set(ref["values"]) - set(now["values"]))] + [f"{k}: new" for k in sorted(set(now["values"]) - set(ref["values"]))]
    for k in sorted(set(ref["values"]) & set(now["values"])):
        a, b = ref["values"][k], now["values"][k]
        if len(a) != len(b):
            out.append(f"{k}: {len(a)} values then, {len(b)} now")
            continue
        scale = max([abs(x) for x in a if x is not None] or [0.0])
        # (a value that is no number on one side only: as far off as can be)
        off = [(math.inf if x is None or y is None else abs(x - y), t, x, y) for t, x, y in zip(ref["t"], a, b)
               if (x is None) != (y is None) or (x is not None and abs(x - y) > 5e-3 * scale + TINY)]
        if off:
            _, t, x, y = max(off)
            out.append(f"{k}: {x} on its Interval, {y} on half of it at {t} s")
    return out


def differences(ref, now):
    """What a run has other than its reference, the worst value of each signal."""
    out = []
    for k in sorted(set(ref["values"]) - set(now["values"])):
        out.append(f"{k}: gone")
    for k in sorted(set(now["values"]) - set(ref["values"])):
        out.append(f"{k}: new")
    if ref["t"] != now["t"]:
        return out + [f"its times: {ref['t'][-1]} s then, {now['t'][-1]} s now"]
    for k in sorted(set(ref["values"]) & set(now["values"])):
        a, b = ref["values"][k], now["values"][k]
        scale = max([abs(x) for x in a if x is not None] or [0.0])
        worst = None
        for t, x, y in zip(ref["t"], a, b):
            if x is None or y is None:
                err = 0.0 if x is y else math.inf
            else:
                err = abs(x - y) - RTOL * max(abs(x), abs(y)) - 1e-6 * scale - TINY
            if err > 0 and (worst is None or err > worst[0]):
                worst = (err, t, x, y)
        if worst:
            out.append(f"{k}: {worst[2]} then, {worst[3]} now at {worst[1]} s")
    # the variables behind the signals, each its mean over the run: the worst first; one that came or
    # went is no difference by itself (a compiler names its own differently), their number said
    da, db = ref.get("digest", {}), now.get("digest", {})
    off = []
    for k in set(da) & set(db):
        x, y = da[k], db[k]
        if x is None or y is None:
            err = 0.0 if x is y else math.inf
        else:
            err = abs(x - y) - RTOL * max(abs(x), abs(y)) - TINY
        if err > 0:
            # (the worst first: by how much of itself it changed)
            part = math.inf if x is None or y is None else abs(x - y) / max(abs(x), abs(y), TINY)
            off.append((part, f"{k}: mean {x} then, {y} now"))
    out += [text for _, text in sorted(off, reverse=True)]
    if out and set(da) != set(db):
        out.append(f"{len(set(da) - set(db))} variables gone, {len(set(db) - set(da))} new")
    return out


def selftest():
    """The comparison itself: alike within the tolerance, a value off, a signal gone, one new."""
    ref = {"t": [1.0, 2.0], "values": {"a": [1.0, 2.0], "b": [0.0, 0.0], "c": [5.0, None]}}
    same = {"t": [1.0, 2.0], "values": {"a": [1.0005, 2.0], "b": [0.0, 5e-10], "c": [5.0, None]}}
    off = {"t": [1.0, 2.0], "values": {"a": [1.0, 2.1], "c": [5.0, 1.0], "d": [0.0, 0.0]}}
    assert differences(ref, same) == [], differences(ref, same)
    assert differences(ref, off) == ["b: gone", "d: new", "a: 2.0 then, 2.1 now at 2.0 s", "c: None then, 1.0 now at 2.0 s"], differences(ref, off)
    assert differences(ref, {"t": [1.0, 3.0], "values": ref["values"]}) == ["its times: 2.0 s then, 3.0 s now"]
    dig = dict(ref, digest={"x.y": 2.0, "x.z": 0.0, "old": 1.0})
    assert differences(dig, dict(ref, digest={"x.y": 2.001, "x.z": 0.0, "new": 1.0})) == []
    assert differences(dig, dict(ref, digest={"x.y": 2.5, "x.z": 0.1, "new": 1.0})) == ["x.z: mean 0.0 then, 0.1 now", "x.y: mean 2.0 then, 2.5 now", "1 variables gone, 1 new"]
    assert grid_differences(ref, same) == [] and grid_differences(ref, {"t": ref["t"], "values": {"a": [1.0, 2.5], "c": [5.0]}}) == ["b: gone", "a: 2.0 on its Interval, 2.5 on half of it at 2.0 s", "c: 2 values then, 1 now"]
    assert grid_differences({"t": [1.0], "values": {"p": [1.0]}}, {"t": [1.0], "values": {"p": [None]}}) == ["p: 1.0 on its Interval, None on half of it at 1.0 s"]
    assert grid_differences({"t": [1.0], "values": {"p": [None]}}, {"t": [1.0], "values": {"p": [1.0]}}) == ["p: None on its Interval, 1.0 on half of it at 1.0 s"]
    small = dict(ref, digest={"leak": 2e-7, "zero": 1e-13})
    assert differences(small, dict(ref, digest={"leak": 9e-7, "zero": -3e-13})) == ["leak: mean 2e-07 then, 9e-07 now"]
    print("corpus.py: its comparison holds")
    return 0


def main():
    if sys.argv[1:] == ["selftest"]:
        return selftest()
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("mode", nargs="?", default="check", choices=["check", "record"])
    ap.add_argument("names", nargs="*", help="only the models whose name contains one of these")
    ap.add_argument("--models", default=os.path.join(ROOT, "examples"))
    ap.add_argument("--ref", default=None, help="the references' folder (default tests/corpus)")
    ap.add_argument("--force", action="store_true", help="record: also what has a reference")
    ap.add_argument("-j", type=int, default=4, help="runs at once")
    ap.add_argument("--half-interval", action="store_true", help="check: each model on half its experiment's Interval; its signals are to stay within half a percent (GRID)")
    ap.add_argument("--repeat", type=int, default=1, help="run each model this often: one that does not run alike each time is said (UNSTEADY)")
    a = ap.parse_args()
    ref_dir = a.ref or os.path.join(ROOT, "tests", "corpus")
    binary = os.environ.get("FABELICA_BIN", os.path.join(ROOT, "src-tauri", "target", "release", "fabelica"))
    # (a package's package.mo is no model: a library's folder of examples has one)
    models = sorted(f[:-3] for f in os.listdir(a.models) if f.endswith(".mo") and f != "package.mo" and (not a.names or any(n in f for n in a.names)))
    # (a folder with an index of its examples, examples/: those it lists; a class an example has beside
    # it, BatchAbort's superstate BatchProduction, is no model to run of its own; one with an
    # experiment of its own that the index does not list yet runs all the same)
    index = os.path.join(a.models, "index.json")
    listed = {e["name"] for t in json.load(open(index)) for e in t["examples"]} if os.path.isfile(index) else None
    own = lambda m: listed is None or m in listed or "experiment(" in open(os.path.join(a.models, m + ".mo")).read()
    models = [m for m in models if own(m)]
    refs = {}
    for m in models:
        p = os.path.join(ref_dir, m + ".json")
        if os.path.isfile(p):
            refs[m] = json.load(open(p))
    if a.mode == "record" and not a.force:
        models = [m for m in models if m not in refs]
    # (a reference's run time ten times over, five minutes at least: past that, a run without end;
    # not less: beside other work on all cores a run of seconds takes a minute)
    limit = lambda m: 900.0 if a.mode == "record" or m not in refs else max(300.0, 10 * refs[m].get("seconds", 0) + 60)
    bad = 0
    os.makedirs(ref_dir, exist_ok=True)
    if a.half_interval:
        # (a model that reads a file beside it finds it: the halved one stands in a folder beside)
        with tempfile.TemporaryDirectory(dir=a.models, prefix=".corpus-half-") as tmp, concurrent.futures.ThreadPoolExecutor(a.j) as pool:
            # (the classes of the folder that are no model of its own, an example's superstate: beside them)
            for f in os.listdir(a.models):
                if f.endswith(".mo") and f != "package.mo" and not own(f[:-3]):
                    shutil.copy(os.path.join(a.models, f), tmp)
            jobs = {m: pool.submit(run, binary, h[0], limit(m) * 3, recorded_at(refs[m], h[1])) for m in models if m in refs for h in [halved(os.path.join(a.models, m + ".mo"), tmp)] if h}
            for m, job in jobs.items():
                now, _, err = job.result()
                diff = [err] if now is None else grid_differences(refs[m], now)
                bad += bool(diff)
                print(f"GRID    {m}: " + "; ".join(diff[:4]) if diff else f"ok      {m}")
        print(f"{len(jobs)} models on half their Interval, {bad} differ" if bad else f"{len(jobs)} models on half their Interval, all as on the whole")
        return 1 if bad else 0
    with concurrent.futures.ThreadPoolExecutor(a.j) as pool:
        jobs = {m: [pool.submit(run, binary, os.path.join(a.models, m + ".mo"), limit(m)) for _ in range(max(1, a.repeat))] for m in models}
        for m in models:
            runs = [j.result() for j in jobs[m]]
            now, secs, err = runs[0]
            # (the same program, the same model, another result: no reference can hold that; a
            # compiler's order of things that is not the same each time)
            # (each with each: two that are both near the first may still be apart)
            good = [r[0] for r in runs if r[0] is not None]
            unlike = [d for i, x in enumerate(good) for y in good[i + 1:] for d in differences(x, y)[:3]]
            if unlike or len({r[0] is None for r in runs}) > 1:
                failed = sorted({r[2] for r in runs if r[0] is None})
                print(f"UNSTEADY {m}: its runs differ among themselves: " + ("; ".join(unlike[:4]) or "one runs, one fails: " + "; ".join(failed)))
                bad += 1
                continue
            if a.mode == "record":
                if now is None:
                    print(f"FAILS   {m}: {err} (no reference written)")
                    bad += 1
                else:
                    json.dump(now, open(os.path.join(ref_dir, m + ".json"), "w"), indent=1, sort_keys=True)
                    print(f"written {m}: {len(now['values'])} signals, {len(now['digest'])} variables, {secs:.1f} s")
            elif m not in refs:
                print(f"NEW     {m}: no reference (scripts/corpus.py record)")
                bad += 1
            elif now is None:
                print(f"FAILS   {m}: {err}")
                bad += 1
            else:
                diff = differences(refs[m], now)
                slow = secs > 2 * refs[m].get("seconds", secs) + 5
                more = now["warnings"] - refs[m].get("warnings", 0)
                # (more warnings: a difference, the compiler's own; slower: a note, as the machine's
                # load is in it; a run that does not end at all fails by its limit above)
                if more > 0:
                    diff.append(f"{more} more warnings ({refs[m].get('warnings', 0)} then)")
                notes = [f"slower: {secs:.0f} s, {refs[m]['seconds']:.0f} s then"] if slow else []
                if diff:
                    bad += 1
                    print(f"DIFFERS {m}: " + "; ".join(diff[:6]) + (f"; and {len(diff) - 6} more" if len(diff) > 6 else ""))
                else:
                    print(f"ok      {m}" + (" (" + ", ".join(notes) + ")" if notes else ""))
    if a.mode == "check":
        gone = sorted(f[:-5] for f in os.listdir(ref_dir) if f.endswith(".json") and not a.names and f[:-5] not in models)
        for g in gone:
            print(f"GONE    {g}: a reference without its model")
        bad += len(gone)
    if a.mode == "record":
        print(f"{len(models) - bad} references written" + (f", {bad} models fail" if bad else ""))
    else:
        print(f"{len(models)} models, {bad} to look at" if bad else f"{len(models)} models, all as recorded")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
