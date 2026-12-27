#!/usr/bin/env python3
# The held-out set (heldout/): plants written without knowing how the prover guesses, each proven by
# induction with its free inputs as heldout/cases.json gives them; a table of the verdicts and why.
# Frozen: a change to the prover that is tuned on these plants makes them no held-out set any more.
# Usage: NOMOSIM_BIN=src-tauri/target/release/fabelica python3 scripts/heldout.py [Model.mo …]
import json, os, subprocess, sys, time

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "heldout")
binary = os.path.abspath(os.environ.get("NOMOSIM_BIN", "src-tauri/target/release/fabelica"))
cases = json.load(open(os.path.join(root, "cases.json")))
only = sys.argv[1:]
total = {}
for c in cases:
    if only and c["model"] not in only:
        continue
    args = [binary, "--mo-prove", c["model"], "--induct"] + [a for f in c["free"] for a in ("--free", f)] + [a for n, (lo, hi) in c.get("range", {}).items() for a in ("--range", f"{n}={lo}..{hi}")]
    t0 = time.time()
    try:
        p = subprocess.run(args, cwd=root, capture_output=True, text=True, timeout=1800)
        v = json.loads(p.stdout)
    except subprocess.TimeoutExpired:
        print(f"{c['model']}: no answer within 1800 s")
        continue
    except json.JSONDecodeError:
        # (its error: the last line that is no rumoca warning)
        err = [l for l in p.stderr.splitlines() if l.strip() and not l.startswith("[rumoca] warning")]
        print(f"{c['model']}: {err[-1][:300] if err else 'no answer'}")
        continue
    print(f"{c['model']}  ({time.time() - t0:.0f} s, flow {json.dumps(v.get('flow'))})")
    for r in v["requirements"]:
        total[r["verdict"]] = total.get(r["verdict"], 0) + 1
        why = (r.get("detail") or "").split("\n")[0]
        print(f"  {r['inst']:<24} {r['verdict']:<14} {why[:150]}")
print("all:", ", ".join(f"{n} {k}" for k, n in sorted(total.items())))
