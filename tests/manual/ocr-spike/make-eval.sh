#!/bin/bash
# Regenerate the scanned subset of the evaluation set (A3): eval/scans-corpus (the scans), eval/scans-truth (their
# text), eval/questions-scans/scans.jsonl. The files are invented text, so they can be published.
set -e
cd "$(dirname "$0")"
ROOT="$(cd ../../.. && pwd)"
T="$(mktemp -d)"
swiftc -O -o "$T/bin" texts.swift evalset.swift main.swift 2>&1 | grep -v warning || true
"$T/bin" --make-eval "$T/out"
rm -rf "$ROOT/eval/scans-corpus" "$ROOT/eval/scans-truth" "$ROOT/eval/questions-scans"
mkdir -p "$ROOT/eval/questions-scans"
mv "$T/out/scans" "$ROOT/eval/scans-corpus"
mv "$T/out/truth" "$ROOT/eval/scans-truth"
mv "$T/out/scans.jsonl" "$ROOT/eval/questions-scans/scans.jsonl"
rm -rf "$T"
ls -la "$ROOT/eval/scans-corpus"
