#!/bin/bash
# The indexing test set of NFR-PERF-04 (as in docs/development/eval-results.md, 7 Dec 2026): 40 generated text PDFs
# of about 30 pages each, from the public dev corpus (`eval/fetch-corpus.py`), lines shuffled per file with a fixed
# seed so the set is the same on every machine. Needs `cupsfilter` (part of macOS).
#   tests/manual/perf/make-corpus.sh eval/data/corpus /tmp/perf-pdfs
set -eu
SRC=${1:-eval/data/corpus}; OUT=${2:-perf-pdfs}; mkdir -p "$OUT"
for i in $(seq 1 40); do
  cat "$SRC"/*.txt | perl -e 'srand(shift); my @l = <STDIN>; for (my $j = $#l; $j > 0; $j--) { my $k = int(rand($j + 1)); @l[$j, $k] = @l[$k, $j]; } print @l[0 .. 899];' "$i" > "$OUT/part-$i.txt"
  cupsfilter -m application/pdf "$OUT/part-$i.txt" > "$OUT/doc-$(printf %02d "$i").pdf" 2>/dev/null
  rm "$OUT/part-$i.txt"
done
echo "$(ls "$OUT"/*.pdf | wc -l | tr -d ' ') PDFs in $OUT"
