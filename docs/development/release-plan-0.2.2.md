# Release plan: 0.2.2

**Written after the fact, 29 Dec 2026.** No plan was written before 0.2.2; this file rebuilds it from the git history (`v0.2.1..v0.2.2`, 7 to 8 Dec 2026), `docs/release-notes/0.2.2.md`, `CHANGELOG.md` and `eval-results.md`, so every release has a plan on file. Where the original intent is not recorded, it says so.

0.2.2 was a stability release: "no new screens" (release notes). It came from a real Candidates collection (a question opening with "Any" came back "not found"), from a panic found while taking the 0.2.1 release screenshots, and from a GPU out-of-memory error shown as an internal error. It also took the first measurement of indexing speed and the first look at where answer time goes.

## Rules for this release

- Same as 0.2.1: experiments on the **dev** split only, no eval answers in prompts, a change that does not help is reverted and logged in `eval-results.md`. Held split not re-run (the only answer-path change is the list opener, which the held questions do not use).
- The list opener ("Any", "Are there") is an English-only rule shipped without the owner's prior approval. 0.2.3 put the keep-or-remove decision to the owner; the owner kept it.
- Nothing pushed or released by me.

## Scope and result

| # | Item | Commits | Result |
| --- | --- | --- | --- |
| 1 | Questions opening with "Any" or "Are there" get the list treatment (one match per line, each cited, 12 passages); `wm-eval --probe`; a broader prompt line (experiment 14) tried and reverted | 1fb277d | Shipped |
| 2 | GPU out-of-memory (llama.cpp `-3`) reported as `ModelOom` with the smaller-model advice; embedding, reranking and the start of an answer retried once; real-model tests capped so `make check` stops failing now and then | a2b5f79 | Shipped |
| 3 | Window key listeners and polling timers removed with the screen that made them | 6dfe964 | Shipped. Reproduced in a browser, not confirmed in the app |
| 4 | Answer tasks, stage timer and elapsed counter stop when the Ask screen goes; random-walk UI check (`tests/manual/ui-fuzz.js`) | d8bb76b | Shipped |
| 5 | Collection screen tasks check the screen is still shown; a mock core whose calls answer after a random delay | 37b4889 | Shipped |
| 6 | The mock core also answers models, settings, agent access, confirmations, compare and threads | 326da40 | Shipped. Seeds 1, 2 and 5 clean on collections; seeds 1 to 5 and 6 on the Ask screen |
| 7 | `wm-eval` reports median seconds per stage; experiment 13 (4 passages instead of 6) reverted | 38676d9 | Shipped as a tool. Experiment lost answers |
| 8 | Stress test: 12 rounds of questions, Stop at different points, unloads, overlapping asks, a racing free-up | 770ba0f | Added to `make check` |
| 9 | `wm-eval --index-only`: indexing speed and memory (NFR-PERF-04), first measurement; packed embedding tried and reverted | edd5ac7 | 5.8 pages/s on an M4 Pro against 10 target; compute-bound |
| 10 | About: Send feedback opens the project's issue page | 0ec5ae3 | Shipped. The app makes no request itself |
| 11 | `serde_json` 1.0.157 (RUSTSEC-2026-0649 and -0650 failed `cargo deny` in CI), `toml` 1.2, `actions/checkout` 7 | d3c5fb5, be99701, 95b1717 | Shipped |
| 12 | Version, release notes, README, RELEASE.md, licences, DMG SHA-256 | 4ff78b7, 8232d28, 89c3867 | Shipped; signed, notarized, stapled 8 Dec 2026 |

## Measurement

- Held split not re-run; 0.2.1 numbers stand (precision 91%, answered 84%, false premises 75%, off-topic 100%).
- Median seconds per stage on dev (8B, reranker, Careful): retrieve and rerank 2.0, read passages 5.0, write draft 0.6, verify and check 1.8; total median 8.6 s, p95 13.0 s.
- Indexing: 5.8 pages/s, 22 passages/s, peak 1.36 GB (1,184 pages). Packing 8 passages per GPU call gained 5% and doubled memory: reverted.

## Not done, carried forward

- Real-app confirmation of the UI panics (only reproduced in a browser).
- Indexing speed below the spec (10 pages/s); 0.2.3 amended the spec to 5 and met it.
- First token, frame time, 8 GB Mac, macOS 14: still unmeasured. 0.2.3 took the first two measurements and the OCR work.
- Answer time about 10 s on 8B; the remaining levers (fewer or shorter passages, a smaller model) cost answers.
