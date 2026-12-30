"""What the main thread was doing, from the file that `SHEER_SAMPLES` names (a build with `--features samples`, not stripped).

    python samples.py samples.txt sheer.exe [--under NAME] [--not NAME] [--top 50] [--dlls folder] [--tree] [--lines NAME] [--least 2]

Each line of the file is one look: where it was, who had called that, and so on. `--under` counts only looks with that name somewhere,
`--lines` says from which line a function has called on."""
import argparse, bisect, collections, os, re, subprocess

p = argparse.ArgumentParser()
p.add_argument("samples"); p.add_argument("exe")
p.add_argument("--under", default=""); p.add_argument("--not", dest="without", default="")
p.add_argument("--top", type=int, default=50); p.add_argument("--dlls", default="/usr/lib/wine/x86_64-windows")
p.add_argument("--tree", action="store_true"); p.add_argument("--lines", default=""); p.add_argument("--least", type=float, default=2)
a = p.parse_args()
known = {}


def symbols(name):
    path = a.exe if name.endswith(".exe") else os.path.join(a.dlls, name)
    out = []
    if os.path.exists(path):
        base = int(re.search(r"ImageBase\s+([0-9a-f]+)", subprocess.run(["objdump", "-p", path], capture_output=True, text=True).stdout)[1], 16)
        for l in subprocess.run(["nm", "-C", path], capture_output=True, text=True).stdout.splitlines():
            if m := re.match(r"([0-9a-f]{8,}) [tT] (.*)", l):
                out.append((int(m[1], 16) - base, m[2]))
    out.sort()
    return [s[0] for s in out], [s[1] for s in out]


def called(place):
    if place not in known:
        name, at = place.rsplit("+", 1)
        if name not in known:
            known[name] = symbols(name)
        starts, names = known[name]
        i = bisect.bisect_right(starts, int(at, 16)) - 1
        s = names[i] if i >= 0 else ""
        s = re.sub(r"<([\w:]+)>::", r"\1::", re.sub(r"::h[0-9a-f]{16}$", "", s))
        s = s if name.endswith(".exe") else f"{name}!{s}"
        if a.lines and a.lines in s and name.endswith(".exe"):
            # The way back is behind the call.
            where = subprocess.run(["addr2line", "-e", a.exe, hex(base() + int(at, 16) - 1)], capture_output=True, text=True).stdout
            s += " " + re.sub(r".*[/\\]|\s.*", "", where.strip())
        known[place] = s
    return known[place]


def base():
    if "base" not in known:
        known["base"] = int(re.search(r"ImageBase\s+([0-9a-f]+)", subprocess.run(["objdump", "-p", a.exe], capture_output=True, text=True).stdout)[1], 16)
    return known["base"]


inside, own, total, looks = collections.Counter(), collections.Counter(), 0, 0
tree = collections.Counter()
for l in open(a.samples):
    names = [called(x) for x in l.split() if x != "?+0"]
    looks += 1
    if not names or a.under and not any(a.under in n for n in names) or a.without and any(a.without in n for n in names):
        continue
    total += 1
    inside.update(set(names))
    own[names[0]] += 1
    if a.tree:
        ours = [n for n in reversed(names) if ".dll!" not in n]
        i = next((i for i, n in enumerate(ours) if a.under in n), 0) if a.under else 0
        for j in range(i, len(ours)):
            tree[tuple(ours[i : j + 1])] += 1
print(f"{total} of {looks} looks")
if a.tree:
    def show(path, depth):
        kids = sorted(((n, k) for k, n in tree.items() if len(k) == len(path) + 1 and k[: len(path)] == path), reverse=True)
        for n, k in kids:
            if n >= total * a.least / 100:
                print(f"{100 * n / total:5.1f}% {'  ' * depth}{k[-1][:120]}")
                show(k, depth + 1)
    show((), 0)
else:
    for title, c, n in (("inside", inside, a.top), ("in itself", own, 16)):
        print(f"--- {title}")
        for k, v in c.most_common(n):
            print(f"{100 * v / total:5.1f}%  {k[:130]}")
