#!/usr/bin/env python3
"""Reads a macOS `sample` file: the call tree of the threads that did the work, pruned, and the
functions by their own time over all threads.  tree.py FILE [MIN_PERCENT] [ROOT_SUBSTRING]"""
import re, subprocess, sys, collections

path = sys.argv[1]; minp = float(sys.argv[2]) if len(sys.argv) > 2 else 3.0; rootsub = sys.argv[3] if len(sys.argv) > 3 else None
lines = open(path, errors="replace").read().split("\n")
a = next(i for i, l in enumerate(lines) if l.startswith("Call graph:")); b = next((i for i, l in enumerate(lines) if l.startswith("Total number in stack")), len(lines))
rows = []
for l in lines[a + 1:b]:
    m = re.match(r"^([ +!:|]*?)(\d+) (.*)$", l)
    if not m: continue
    name = m.group(3)
    name = re.sub(r"\s+\(in [^)]*\).*$", "", name); name = re.sub(r"\s+\+ \d+.*$", "", name).strip()
    rows.append((len(m.group(1)), int(m.group(2)), name))
names = sorted({r[2] for r in rows})
try:
    out = subprocess.run(["llvm-cxxfilt"], input="\n".join(names), capture_output=True, text=True).stdout.split("\n")
    dem = dict(zip(names, out))
except FileNotFoundError:
    dem = {n: n for n in names}
def short(n):
    n = dem.get(n, n)
    n = re.sub(r"<([^<>]|<[^<>]*>)*>", "<>", n); n = re.sub(r"::\{closure#\d+\}", "{}", n); n = re.sub(r"\[[0-9a-f]{16}\]", "", n)
    return n[:150]
# own time: a row's count minus its children's
own = collections.Counter(); stack = []
kids = collections.defaultdict(int)
for i, (d, c, n) in enumerate(rows):
    while stack and stack[-1][0] >= d: stack.pop()
    if stack: kids[stack[-1][1]] += c
    stack.append((d, i))
for i, (d, c, n) in enumerate(rows):
    own[short(n)] += c - kids[i]
total = sum(c for d, c, n in rows if n.startswith("Thread_"))
threads = [(i, c, n) for i, (d, c, n) in enumerate(rows) if n.startswith("Thread_")]
print(f"samples: {total} over {len(threads)} threads (1 sample = 1 ms of one thread)")
# the tree below the frame that holds ROOT_SUBSTRING (else each thread's root), pruned
def subtree(i):
    d0 = rows[i][0]; j = i + 1
    while j < len(rows) and rows[j][0] > d0: j += 1
    return range(i, j)
starts = [i for i, (d, c, n) in enumerate(rows) if rootsub and rootsub in short(n)]
seen = set(); roots = []
for i in starts:
    if i in seen: continue
    roots.append(i); seen.update(subtree(i))
if not rootsub: roots = [t[0] for t in threads]
for r in roots:
    base = rows[r][1]
    if base < total * 0.003: continue
    print(f"\n== {short(rows[r][2])}: {base} ms")
    last = {}
    for i in subtree(r):
        d, c, n = rows[i]
        if c < base * minp / 100: continue
        par = max((v for k, v in last.items() if k < d), default=None, key=lambda v: v[0]) if False else None
        # shown when it is clearly less than the frame shown above it (a chain of equal counts shows its last)
        up = [last[k] for k in last if k < d]
        for k in [k for k in last if k >= d]: del last[k]
        last[d] = c
        nxt = rows[i + 1] if i + 1 < len(rows) else (0, 0, "")
        chain = nxt[0] > d and nxt[1] >= c * 0.97
        if chain and i != r: continue
        print(f"{'  ' * min(sum(1 for k in last if k < d), 14)}{c:6d}  {short(n)}")
print("\n== own time, all threads")
for n, c in own.most_common(28):
    if c < total * 0.006: break
    print(f"{c:6d}  {100 * c / total:4.1f} %  {n}")
