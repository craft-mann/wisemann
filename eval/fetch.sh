#!/bin/sh
# Downloads the public evaluation data into eval/data (not committed). Checksums are pinned.
# SQuAD 2.0 dev set: Rajpurkar et al., CC BY-SA 4.0. 35 Wikipedia articles, 11,873 questions, half unanswerable.
set -eu
cd "$(dirname "$0")"
mkdir -p data
f=data/squad-dev-v2.0.json
want=80a5225e94905956a6446d296ca1093975c4d3b3260f1d6c8f68bc2ab77182d8
if [ ! -f "$f" ]; then
  curl -fsSL -o "$f" https://rajpurkar.github.io/SQuAD-explorer/dataset/dev-v2.0.json
fi
got=$(shasum -a 256 "$f" | cut -d' ' -f1)
[ "$got" = "$want" ] || { echo "checksum mismatch for $f: $got" >&2; rm -f "$f"; exit 1; }
echo "ok: $f"
