#!/usr/bin/env python3
"""compare.py old new [filter]: puts what `--measure` found with two copies side by side.

`old` and `new` are the beginnings of the names of their files: old.start.txt, old.views.txt, old.rest.txt,
old.change.txt."""
import os
import statistics
import sys


def read(name):
    out = {}
    for kind in ("start", "views", "rest", "change"):
        path = f"{name}.{kind}.txt"
        if not os.path.exists(path):
            continue
        found = {}
        for line in open(path, encoding="utf-8"):
            what, unit, n, mid, worst = line.rstrip("\n").split("\t")
            found.setdefault((what, unit), []).append((int(n), float(mid), float(worst)))
        # What was measured again on its own counts.
        out.update(found)
    # A start is one line each time. Everything else has been summed up already.
    return {k: (sum(x[0] for x in v), statistics.median(x[1] for x in v), max(x[2] for x in v)) for k, v in out.items()}


def main():
    old, new = read(sys.argv[1]), read(sys.argv[2])
    want = sys.argv[3] if len(sys.argv) > 3 else ""
    print(f"{'':38}{'':>4} {'n':>4} {'old':>10} {'worst':>10} {'new':>10} {'worst':>10} {'gain':>9}")
    for (what, unit), (n, mid, worst) in old.items():
        if want not in what:
            continue
        m = new.get((what, unit))
        if m is None:
            print(f"{what:38}{unit:>4} {n:4} {mid:10.3f} {worst:10.3f} {'-':>10}")
            continue
        gain = "same" if mid == m[1] else "all" if m[1] == 0 else f"{mid / m[1]:.1f}x"
        print(f"{what:38}{unit:>4} {n:4} {mid:10.3f} {worst:10.3f} {m[1]:10.3f} {m[2]:10.3f} {gain:>9}")
    for (what, unit), (n, mid, worst) in new.items():
        if (what, unit) not in old and want in what:
            print(f"{what:38}{unit:>4} {n:4} {'-':>10} {'':>10} {mid:10.3f} {worst:10.3f}")


if __name__ == "__main__":
    main()
