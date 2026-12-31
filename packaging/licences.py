#!/usr/bin/env python3
"""Writes data/third-party-licences.txt: the notices of the Rust packages that are part of the programs.

Run it after every change of Cargo.lock. With --check, it only says whether the file is up to date.
"""

import json, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "data/third-party-licences.txt"
NAMES = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.I)


def used(meta):
    """What the programs are linked with: neither tests nor what only builds need."""
    nodes = {node["id"]: node for node in meta["resolve"]["nodes"]}
    todo, seen = list(meta["workspace_members"]), set()
    while todo:
        this = todo.pop()
        if this not in seen:
            seen.add(this)
            todo += [d["pkg"] for d in nodes[this]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return seen - set(meta["workspace_members"])


def main():
    wanted, packages = set(), {}
    for system in "x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc":
        command = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", system]
        meta = json.loads(subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout)
        wanted |= used(meta)
        packages |= {package["id"]: package for package in meta["packages"]}
    texts, names, missing = {}, [], []
    for package in sorted((packages[id] for id in wanted), key=lambda p: (p["name"], p["version"])):
        name = f"{package['name']} {package['version']}"
        names.append(f"{name}: {package['license'] or 'see its text below'}")
        folder = pathlib.Path(package["manifest_path"]).parent
        files = sorted(f for f in folder.iterdir() if f.is_file() and NAMES.match(f.name))
        if not files:
            missing.append(name)
        for file in files:
            lines = file.read_text("utf-8", "replace").replace("\r\n", "\n").split("\n")
            text = "\n".join(line.rstrip() for line in lines).strip("\n")
            texts.setdefault(text, []).append(name)
    line = "=" * 80
    parts = ["The programs of Ntfly contain these Rust packages, under the licences named here.\n"]
    parts += ["\n".join(names) + "\n"]
    if missing:
        parts += ["These come without a text of their own, and are used under the licence named above:\n" + ", ".join(missing) + "\n"]
    parts += [f"{line}\n{', '.join(dict.fromkeys(owners))}\n{line}\n\n{text}\n" for text, owners in texts.items()]
    result = "\n".join(parts)
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text("utf-8") != result:
            sys.exit("data/third-party-licences.txt is out of date. Run packaging/licences.py.")
        return
    OUT.write_text(result, "utf-8", newline="\n")
    print(f"{len(names)} packages, {len(texts)} texts, {len(missing)} without one: {', '.join(missing)}")


main()
