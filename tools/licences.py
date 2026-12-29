#!/usr/bin/env python3
"""Writes THIRD-PARTY.md: the licences of the libraries and of the typeface that are in the program.
Run it after a change to the dependencies: python3 tools/licences.py"""
import json
import subprocess
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"


def run(*args):
    return subprocess.run(["cargo", *args], cwd=TOP, check=True, capture_output=True, text=True).stdout


def texts(folder, licence):
    """The files that hold the licence. Where there is a choice, MIT is the shortest that will do."""
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "UNLICENSE", "NOTICE")))
    mit = [f for f in files if "MIT" in f.name.upper()]
    return mit if mit and " OR " in licence and " AND " not in licence else files


tree = run("tree", "--locked", "-e", "normal", "--target", TARGET, "-p", "smooth-shell", "--prefix", "none", "-f", "{p}")
used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
found = [p for p in json.loads(run("metadata", "--locked", "--format-version", "1"))["packages"] if (p["name"], "v" + p["version"]) in used and p["source"]]
found.sort(key=lambda p: (p["name"], p["version"]))

by_text = {}
rows = []
for p in found:
    rows.append(f"| [{p['name']}]({p['repository']}) | {p['version']} | {p['license']} |")
    here = texts(Path(p["manifest_path"]).parent, p["license"])
    if not here:
        print("no text:", p["name"], p["license"])
    for f in here:
        text = f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
        by_text.setdefault(text, []).append(p["name"])

out = [
    "# What is in the program, and its licences",
    "The program itself is under the [GPL 3.0](LICENSE). It is a modified copy of [Smooth](https://github.com/fursonek/smooth), of which the crates `motion`,\n"
    "`shapes` and `compose` are under MIT or Apache-2.0. All of this comes along with it. This page is written by `tools/licences.py`.",
    "| | | |\n|---|---|---|\n" + "\n".join(rows) + "\n| [The standard library of Rust](https://github.com/rust-lang/rust) | | MIT OR Apache-2.0 |\n| [Inter](https://github.com/rsms/inter), the typeface | 4.0 | OFL-1.1 |",
    "## Inter",
    "```\n" + (TOP / "crates/shell/res/inter/OFL.txt").read_text(encoding="utf-8").strip() + "\n```",
]
for text, names in sorted(by_text.items(), key=lambda t: t[1]):
    out += ["## " + ", ".join(dict.fromkeys(names)), "```\n" + text + "\n```"]
(TOP / "THIRD-PARTY.md").write_text("\n\n".join(out) + "\n", encoding="utf-8")
print(len(found), "libraries,", len(by_text), "texts")
