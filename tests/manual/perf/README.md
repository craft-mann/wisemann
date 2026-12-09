# Performance scripts (NFR-PERF, release 0.2.3 A1)

`run.sh` measures the performance rows of spec 02 from a **built bundle** plus one helper binary, in throwaway profiles. It needs no Rust, Node or browser on the machine it measures, so the same files run on the 8 GB Mac (A4): copy `WiseMann.app`, `wm-eval`, a corpus folder and the models folder over.

```sh
cargo build --release -p wm-eval                       # once, on the build machine
tests/manual/perf/run.sh --bundle target/bundle/WiseMann.app --eval target/release/wm-eval \
    --corpus eval/data/corpus --models ~/.wisemann-dev/models --runs 5
```

Models needed: `bge-m3-q8_0` and an answer model (Qwen3 4B on an 8 GB Mac, the largest that fits elsewhere); the probe uses the largest installed unless the machine only has one. Results go to `perf-<date>.txt` as `RESULT` lines; copy them into `docs/development/performance.md` with the machine line.

| Row | What `run.sh` does | Limits |
| --- | --- | --- |
| NFR-PERF-01 cold start | Starts `wm-desktop` with a fresh profile and times process start to the first window through System Events | Needs Accessibility permission for the terminal; otherwise prints `unmeasured` and you time it with a screen recording. The daemon's own start (socket answering) is printed too, as a lower bound |
| NFR-PERF-02 first token | `wm-eval --probe-repeat N`: time from asking to the first piece of the draft, once with the models freed before each run, once with them loaded | Over the `--corpus` collection (about 20 files), not 1,000; the spec's figure is for 1,000 files and the 14B model, so say which model and size ran |
| NFR-PERF-04 indexing | `wm-eval --index-only`: pages per second, highest memory | Same corpus as the 0.2.2 number (5.8 pages/s) so the two compare |
| NFR-PERF-05 idle memory | RSS of `wm-daemon` and of the whole app, no model loaded | |
| NFR-PERF-08 CLI latency | `wisemann status` 20 times against a running daemon | A client that is not approved yet may get an error answer; the round trip is still timed |
| NFR-PERF-03 retrieval at 100,000 passages | not scripted here | Needs a 100,000-passage index; separate run |
| NFR-PERF-07 frame time | not scripted: a shipping bundle has no inspector. `frame-time.js` is pasted into the Web Inspector of a debug build (`make bundle-dev`) | So it cannot be measured on the floor machine unless that machine runs a debug build |

Rules: quit other heavy apps first; plug the laptop in; leave it idle for a minute before starting; do not run the script on your own profile (it never opens it).
