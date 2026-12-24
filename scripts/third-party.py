#!/usr/bin/env python3
"""Writes THIRD-PARTY.txt: the licenses of every library built into the program. --check only compares."""
import json
import pathlib
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", "aarch64-apple-darwin"],
    cwd=root, check=True, capture_output=True, text=True).stdout)
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

# Follow normal dependencies only: build scripts and macros run at build time and are not in the program.
seen, queue = set(), [meta["resolve"]["root"]]
while queue:
    for dep in nodes[queue.pop()]["deps"]:
        macro = any("proc-macro" in t["kind"] for t in packages[dep["pkg"]]["targets"])
        if dep["pkg"] not in seen and not macro and any(k["kind"] is None for k in dep["dep_kinds"]):
            seen.add(dep["pkg"])
            queue.append(dep["pkg"])

out = ["mac-vitals includes these libraries.\n"]
for p in sorted((packages[i] for i in seen), key=lambda p: p["name"]):
    out.append(f"\n{'=' * 80}\n{p['name']} {p['version']} ({p['license']})\n{p['repository'] or ''}\n")
    folder = pathlib.Path(p["manifest_path"]).parent
    for f in sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))):
        out.append(f"\n--- {f.name}\n{f.read_text(errors='replace').strip()}\n")
text = "".join(out)

path = root / "THIRD-PARTY.txt"
if "--check" in sys.argv:
    if not path.exists() or path.read_text() != text:
        sys.exit("THIRD-PARTY.txt is out of date: run scripts/third-party.py")
else:
    path.write_text(text)
print(f"{len(seen)} libraries")
