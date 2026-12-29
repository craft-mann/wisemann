# Performance, measured (0.2.3, A1)

First run of `tests/manual/perf/run.sh` (see its README), 9 Dec 2026, **Apple M4 Pro, 48 GB, macOS 26.6.2**, on the 0.2.2 bundle (the app code is unchanged in the paths measured), answer model Qwen3 8B Q4 with the reranker, plugged in, other apps open. One machine, one run of 5 samples per row: treat differences under about 10% as noise. The 8 GB Mac run (A4) is not done.

| NFR | Target | Measured | Verdict |
| --- | --- | --- | --- |
| 01 cold start to window | 1.5 s | Daemon answering on its socket after 40 to 75 ms. **The window itself was not measured** (needs Accessibility permission for the terminal; `--skip-app` was used). 0.1.0 had 170 ms by hand | **Not measured** |
| 02 time to first answer token | 2.5 s (14B, 1,000 files) | **8.95 s** median with models loaded (8.6 to 9.7 s); **9.85 s** median when the models must load first (8.4 to 13.7 s, files in the page cache). Qwen3 8B, reranker on, a 20-file collection | **Not met.** Not the spec's setup (8B not 14B, 20 files not 1,000), and a smaller collection should be faster, so a 1,000-file run would not be better. The time is the stages before the first piece: retrieve and rerank about 2 s, read six passages about 5 s (`eval-results.md`, 0.2.2). Two earlier runs of the same probe gave 7.4 to 7.8 s: the spread between runs is 15% |
| 03 retrieval at 100,000 passages | 400 ms | not measured | **Not measured** (needs a 100,000-passage index) |
| 04 indexing | 5 pages/s (amended) | **7.1 to 7.6 pages/s** over three runs (24 to 25 passages/s), 40 generated text PDFs, 1,209 pages, 4,020 passages in 160 to 171 s, highest memory 1.26 GB. The 0.2.2 figure was 5.8 pages/s on a 1,184-page set of the same kind | **Met** (spec amended 9 Dec). The set is not the same file: generated again, 4,020 passages not 4,587, so the 0.2.2 and 0.2.3 figures are close but not equal |
| 05 idle memory | 250 MB | `wm-daemon` idle: **15 MB** resident. Whole app with the window open was not measured | **Met for the daemon; app not measured** |
| 06 bundle size | 300 MB | about 297 MB (unchanged since the amendment) | Met |
| 07 frame time | no frame over 32 ms in 60 s | not measured: a shipping bundle has no inspector. `frame-time.js` runs in a debug build | **Not measured** |
| 08 CLI latency | 100 ms | `wisemann status`: **8 ms** median, 17 ms worst of 20 (agent access was off, so the answer was the "access off" reply; the round trip is what is timed) | **Met** |

## What this says

- Indexing and the CLI are fine. First-token time is the real gap: about 9 s against a 2.5 s target. It is a pipeline cost (search, rerank, reading the passages), not model load; loading adds about 1 s on a warm disk. Reducing it means fewer or shorter passages (experiment 13 lost answers) or a smaller model, so it is a decision for the owner, or a restated target (for example "first token within 10 s on 8B").
- Three rows are still open: the window start (rerun without `--skip-app` after granting Accessibility), the frame time (needs a debug build) and 100,000-passage retrieval.
- The first run had two script bugs that made rows come out empty before the figures above were taken (readiness check, and a cold-start option that cannot work because unloading is a quit-time operation); the figures here are from the fixed script, run 4 of 4.

# Performance, measured again (0.2.4, 29 Dec 2026)

`tests/manual/perf/run.sh` on the signed 0.2.4 bundle, same machine as above (**Apple M4 Pro, 48 GB, macOS 26.6.2**), answer model Qwen3 8B Q4 with the reranker. The Mac was **not idle**: load average 4 to 7 (VS Code, WindowServer, Spotlight), so treat small differences as noise. Indexing was timed separately with `wm-eval --index-only` on the 40 generated PDFs (`make-corpus.sh`).

| NFR | Target | Measured | Verdict |
| --- | --- | --- | --- |
| 02 time to first answer token | 2.5 s (14B, 1,000 files) | **6.65 s** median with models loaded (6.62 to 6.70 s); **7.13 s** when the models must load first (6.90 to 7.20 s). Qwen3 8B, 20-file collection | **Not met**, and not the spec's setup (8B, 20 files). Faster than 0.2.3 (8.95 s) |
| 03 retrieval at 100,000 passages | 400 ms | p50 67 ms, p95 118 ms (`scale.rs`, `--ignored`) | **Met** |
| 04 indexing | 5 pages/s | **6.9 to 7.6 pages/s** over three runs, 40 PDFs, 1,209 pages, 4,020 passages in 159 to 176 s, highest memory 1.27 GB | **Met** |
| 05 idle memory | 250 MB | daemon 15 MB; whole app with the window open **121 MB** | **Met** |
| 08 CLI latency | 100 ms | `wisemann status` 9 ms median, 23 ms worst of 20 | **Met** |
| 01 window start, 07 frame time | 1.5 s; 32 ms | not measured (needs Accessibility for the terminal; needs a debug build with the inspector) | **Not measured** |

An earlier run the same day, taken while a build was running (load 7 to 10), gave 12.3 s first token and a 3 s daemon start, and an indexing figure of 0.8 pages/s because the PDF folder was empty and the script fell back to a small text corpus. These are not results: first-token time moves by about 5 s with machine load, so measure it on an idle Mac.
