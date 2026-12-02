#!/usr/bin/env python3
"""Write THIRD_PARTY_LICENSES.md: every Rust crate that ends up in the shipped programs, with its licence
text. Reads the crate sources cargo already downloaded; needs no network. Run from the repo root:

    python3 scripts/third-party-licenses.py

Covers the normal (non-dev) dependencies of the app, daemon, CLI and MCP server on Apple Silicon macOS and of
the UI (WebAssembly). Re-run it whenever Cargo.lock changes (the release checklist says so).
"""
import hashlib, json, os, subprocess, sys
from collections import defaultdict

ROOTS = {
    "aarch64-apple-darwin": ["wm-desktop", "wm-daemon", "wm-cli", "wm-mcp"],
    "wasm32-unknown-unknown": ["wm-ui"],
}
LICENSE_NAMES = ("license", "licence", "copying", "notice", "unlicense", "copyright")


def metadata(target):
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
        check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(out)


def shipped(meta, roots):
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    start = [i for i, p in pkgs.items() if p["name"] in roots and p["source"] is None]
    seen, stack = set(), list(start)
    while stack:
        i = stack.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            if any(k["kind"] in (None, "build") for k in d["dep_kinds"]):
                stack.append(d["pkg"])
    return [pkgs[i] for i in seen if pkgs[i]["source"] is not None]


def license_files(pkg):
    root = os.path.dirname(pkg["manifest_path"])
    found = []
    for name in sorted(os.listdir(root)):
        low = name.lower()
        path = os.path.join(root, name)
        if os.path.isfile(path) and low.startswith(LICENSE_NAMES):
            with open(path, encoding="utf-8", errors="replace") as f:
                found.append((name, f.read().strip()))
    if not found and pkg.get("license_file"):
        p = os.path.join(root, pkg["license_file"])
        if os.path.isfile(p):
            with open(p, encoding="utf-8", errors="replace") as f:
                found.append((pkg["license_file"], f.read().strip()))
    return found


def vendored_licenses(pkg):
    """llama-cpp-sys-2 carries llama.cpp (and ggml) as a vendored subfolder with its own licence."""
    root = os.path.dirname(pkg["manifest_path"])
    found = []
    for dirpath, dirs, files in os.walk(root):
        depth = dirpath[len(root):].count(os.sep)
        if depth > 2:
            dirs[:] = []
            continue
        for name in files:
            if depth > 0 and name.lower() in ("license", "license.md", "license.txt"):
                with open(os.path.join(dirpath, name), encoding="utf-8", errors="replace") as f:
                    found.append((os.path.relpath(os.path.join(dirpath, name), root), f.read().strip()))
    return found


MIT_TEMPLATE = """MIT License

Copyright (c) the authors of the crate

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def main():
    crates = {}
    for target, roots in ROOTS.items():
        for p in shipped(metadata(target), roots):
            crates[(p["name"], p["version"])] = p
    rows, texts, missing, missing_rows = [], defaultdict(list), [], []
    for (name, version), p in sorted(crates.items()):
        files = license_files(p)
        if name.startswith("llama-cpp-sys"):
            files += vendored_licenses(p)
        rows.append((name, version, p.get("license") or "see licence file", p.get("repository") or ""))
        if not files:
            missing.append(f"{name} {version}")
            missing_rows.append(rows[-1])
        for _, text in files:
            texts[hashlib.sha256(text.encode()).hexdigest()].append((name, version, text))
    out = [
        "# Third-party licenses\n",
        "WiseMann is Apache-2.0 (see `LICENSE`). The programs it ships contain the open-source Rust crates listed "
        "below, under their own licences, reproduced here as their authors require. Models and fonts are listed "
        "in `NOTICE`.\n",
        "Generated by `scripts/third-party-licenses.py` from `Cargo.lock`. Do not edit by hand.\n",
        f"## Crates ({len(rows)})\n",
        "| Crate | Version | Licence |", "| --- | --- | --- |",
    ]
    out += [f"| {n} | {v} | {l} |" for n, v, l, _ in rows]
    out.append("\n## Licence texts\n")
    for _, group in sorted(texts.items(), key=lambda kv: (-len(kv[1]), kv[1][0][0])):
        names = sorted({f"{n} {v}" for n, v, _ in group})
        out.append("### Used by: " + ", ".join(names) + "\n")
        out.append("```text\n" + group[0][2] + "\n```\n")
    if missing_rows:
        out.append("## Crates without their own licence file\n")
        out.append(
            "These crates are published without a licence file (their repository keeps one at its root). Each is "
            "licensed as declared below; the standard text of that licence follows. The copyright holders are the "
            "authors named in each crate's repository.\n"
        )
        out += [f"- {n} {v}: {l}" + (f" ({r})" if r else "") for n, v, l, r in missing_rows]
        out.append("\n### Apache License 2.0 (standard text)\n")
        with open("LICENSE", encoding="utf-8") as f:
            out.append("```text\n" + f.read().strip() + "\n```\n")
        out.append("### MIT License (standard text)\n")
        out.append("```text\n" + MIT_TEMPLATE + "\n```\n")
    with open("THIRD_PARTY_LICENSES.md", "w", encoding="utf-8") as f:
        f.write("\n".join(out))
    print(f"{len(rows)} crates, {len(texts)} distinct licence texts, {len(missing)} without a licence file")
    for m in missing:
        print("  no licence file:", m, file=sys.stderr)


if __name__ == "__main__":
    main()
