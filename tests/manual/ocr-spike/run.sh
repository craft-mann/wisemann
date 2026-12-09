#!/bin/bash
# Build and run the Vision spike. Output images go to the directory given (default: a temp dir), nothing is kept in the repo.
set -e
cd "$(dirname "$0")"
OUT="${1:-$(mktemp -d)/ocr-spike}"
swiftc -O -o "$OUT.bin" texts.swift evalset.swift main.swift 2>&1 | grep -v warning || true
"$OUT.bin" "$OUT"
echo "images in $OUT"
