#!/bin/bash
# Performance measurements for the NFR-PERF rows of spec 02 (0.2.3, A1). Runs from a built bundle plus one helper
# binary (`wm-eval`, built with `cargo build --release -p wm-eval`); needs no Rust, Node or browser on the machine
# being measured. Everything runs in throwaway profiles: your own data is never opened.
#
#   tests/manual/perf/run.sh --bundle target/bundle/WiseMann.app --eval target/release/wm-eval \
#       --corpus eval/data/corpus --models ~/.wisemann-dev/models [--question "..."] [--runs 5] [--skip-app]
#
# Prints one `RESULT` line per measurement and writes the same lines to --out (default perf-<date>.txt).
# Bash 3.2 compatible (the macOS one); timing uses perl.
set -u
BUNDLE=target/bundle/WiseMann.app EVAL=target/release/wm-eval CORPUS=eval/data/corpus MODELS="$HOME/.wisemann-dev/models"
PDFS=""
QUESTION="Thời gian thử việc tối đa là bao lâu?" RUNS=5 SKIP_APP=0 OUT="perf-$(date +%Y%m%d-%H%M).txt" ANSWER_MODEL=qwen3-4b-q4_k_m
while [ $# -gt 0 ]; do case "$1" in
  --bundle) BUNDLE=$2; shift 2;; --eval) EVAL=$2; shift 2;; --corpus) CORPUS=$2; shift 2;;
  --models) MODELS=$2; shift 2;; --question) QUESTION=$2; shift 2;; --runs) RUNS=$2; shift 2;;
  --model) ANSWER_MODEL=$2; shift 2;; --skip-app) SKIP_APP=1; shift;; --pdfs) PDFS=$2; shift 2;; --out) OUT=$2; shift 2;; *) echo "unknown option $1" >&2; exit 2;;
esac; done
MAC="$BUNDLE/Contents/MacOS"
for f in "$MAC/wm-daemon" "$MAC/wisemann" "$EVAL"; do [ -x "$f" ] || { echo "missing $f" >&2; exit 2; }; done
now_ms() { perl -MTime::HiRes=time -e 'printf "%d\n", time()*1000'; }
rss_mb() { echo $(( $(ps -o rss= -p "$1" | tr -d ' ') / 1024 )); }
say() { echo "RESULT $*" | tee -a "$OUT"; }
WORK=$(mktemp -d); trap 'kill $DPID $APID 2>/dev/null; rm -rf "$WORK"' EXIT
DPID=""; APID=""
: > "$OUT"
say "machine=$(sysctl -n hw.model) chip=$(sysctl -n machdep.cpu.brand_string) memory_gb=$(( $(sysctl -n hw.memsize) / 1073741824 )) macos=$(sw_vers -productVersion) app=$(defaults read "$PWD/$BUNDLE/Contents/Info" CFBundleShortVersionString 2>/dev/null || echo "?")"

# NFR-PERF-05 idle memory, NFR-PERF-08 CLI latency, and the daemon's own cold start (a lower bound for NFR-PERF-01).
export WISEMANN_DATA_DIR="$WORK/daemon" WISEMANN_SOCKET="$WORK/wm.sock"; mkdir -p "$WISEMANN_DATA_DIR"
T0=$(now_ms); "$MAC/wm-daemon" >/dev/null 2>&1 & DPID=$!
until [ -S "$WISEMANN_SOCKET" ]; do
  kill -0 $DPID 2>/dev/null || { say "NFR-PERF-01 daemon_start=failed"; break; }
  [ $(( $(now_ms) - T0 )) -gt 30000 ] && { say "NFR-PERF-01 daemon_start=timeout"; break; }
  sleep 0.02
done
say "NFR-PERF-01(daemon only, not the window) daemon_ready_ms=$(( $(now_ms) - T0 ))"
sleep 5
say "NFR-PERF-05 idle_rss_mb=$(rss_mb $DPID) (daemon, no model loaded, 5 s after start; target <= 250)"
LAT=""; for i in $(seq 1 20); do a=$(now_ms); "$MAC/wisemann" status >/dev/null 2>&1; LAT="$LAT $(( $(now_ms) - a ))"; done
SORTED=$(echo $LAT | tr ' ' '\n' | sort -n | tr '\n' ' ')
say "NFR-PERF-08 status_ms median=$(echo $SORTED | cut -d' ' -f10) max=$(echo $SORTED | awk '{print $NF}') (20 runs; target <= 100)"
kill $DPID; wait $DPID 2>/dev/null; DPID=""

# NFR-PERF-01: the window. Needs Accessibility permission for the terminal (System Settings > Privacy).
if [ "$SKIP_APP" = 0 ]; then
  export WISEMANN_DATA_DIR="$WORK/app" WISEMANN_SOCKET="$WORK/app.sock"; mkdir -p "$WISEMANN_DATA_DIR"
  T0=$(now_ms); "$MAC/wm-desktop" >/dev/null 2>&1 & APID=$!
  while :; do
    n=$(osascript -e 'tell application "System Events" to count windows of (first process whose unix id is '$APID')' 2>/dev/null)
    [ "${n:-0}" -ge 1 ] 2>/dev/null && { say "NFR-PERF-01 window_ms=$(( $(now_ms) - T0 )) (process start to first window; target <= 1500)"; break; }
    [ -z "$n" ] && [ $(( $(now_ms) - T0 )) -gt 5000 ] && { say "NFR-PERF-01 window_ms=unmeasured (osascript refused: give this terminal Accessibility access, or time it with a screen recording)"; break; }
    [ $(( $(now_ms) - T0 )) -gt 30000 ] && { say "NFR-PERF-01 window_ms=timeout"; break; }
    sleep 0.02
  done
  sleep 3; say "NFR-PERF-05 idle_rss_mb_app=$(rss_mb $APID) (whole app, window open, no model loaded)"
  kill $APID; wait $APID 2>/dev/null; APID=""
fi

# NFR-PERF-04 indexing speed (text and mixed files in $CORPUS).
unset WISEMANN_DATA_DIR WISEMANN_SOCKET
say "NFR-PERF-04 $("$EVAL" --index-only --corpus "${PDFS:-$CORPUS}" --models "$MODELS" 2>/dev/null | tail -1)"

# NFR-PERF-02 time to the first piece of the draft: models unloaded (every run pays the load), then loaded.
mkdir -p "$WORK/probe"
ARGS=(--probe "$WORK/probe" --probe-collection perf --probe-question "$QUESTION" --models "$MODELS" --model "$ANSWER_MODEL" --rerank)
"$EVAL" "${ARGS[@]}" --probe-corpus "$CORPUS" --probe-repeat 1 >/dev/null 2>&1   # indexes the corpus once; later runs reuse the profile
# Unloaded: a new process per sample, so the first question pays the model load (the files are in the page cache
# after the first run; for a cold-disk figure run `sudo purge` before the script).
COLDV=""; for i in $(seq 1 "$RUNS"); do
  COLDV="$COLDV $("$EVAL" "${ARGS[@]}" --probe-repeat 1 2>/dev/null | sed -n 's/^RESULT.* first_piece=\([0-9.]*\)s.*/\1/p')"
done
med() { echo "$@" | tr ' ' '\n' | grep . | sort -n | awk '{a[NR]=$1} END {if (NR) printf "median=%.2fs min=%.2fs max=%.2fs runs=%d", a[int((NR+1)/2)], a[1], a[NR], NR}'; }
WARM=$("$EVAL" "${ARGS[@]}" --probe-repeat "$((RUNS+1))" 2>/dev/null | grep RESULT)
WARMV=$(echo "$WARM" | sed -n '2,$p' | sed -n 's/.* first_piece=\([0-9.]*\)s.*/\1/p')
say "NFR-PERF-02 first_piece unloaded (new process, load included): $(med $COLDV) (target <= 2.5 on 14B, 1,000 files)"
say "NFR-PERF-02 first_piece loaded (run 1 of $((RUNS+1)) dropped): $(med $WARMV)"
echo "$WARM" | sed 's/^/DETAIL warm /' >> "$OUT"
say "NFR-PERF-07 not scripted: no inspector in a shipping bundle; see tests/manual/perf/README.md"
echo "written to $OUT"
