# Release plan: 0.2.3

Written 9 Dec 2026, after 0.2.2. Two blocks of work, both taken from `release-plan-0.2-0.3.md` and the 0.2.2 known gaps:

- **A. Scanned documents (OCR) and the readiness checks**: scans and photos read through macOS Vision, the 8 GB Mac run, the macOS 14 viewer check, an eval set with scans.
- **B. Hardening**: every remaining `spawn_local` read line by line, the UI fuzz extended to the viewer and to real citations, the held-out set re-run once.

0.2.2 said "no new features". This release has one on purpose (OCR). It is the most requested file type, and the spec already marks scans "needs OCR". The rest of the 0.3 plan (accessibility pass, opt-in update check) stays in 0.3.

## Rules for this release

- Same as 0.2.1 and 0.2.2: experiments on the **dev** split only; the **held** split runs **once**, on the final candidate. No eval answers in prompts. No language-specific rule without the owner's approval. A change that does not help is reverted and logged in `eval-results.md`.
- Spec: the owner approved the amendments on 9 Dec 2026 and they are applied (`02`: NFR-PERF-04 to 5 pages/s, NFR-PERF-06 to 300 MB, new FR-COL-08 OCR, NFR-QUAL-03, `recognised` on passages, indexing step 3; `04`: `recognised` on `PassageCard`; `01`: OCR moved to 0.2.3). Any further spec change still needs the owner's approval.
- Parity: anything visible to a user also reaches the CLI and MCP (`wisemann` output and the MCP tool results say a passage was recognised from a scan). Strings in English and Vietnamese. Tokens, not colours.
- Real documents (the owner's resumes and others) are third-party personal data: throwaway copies, deleted afterwards, report counts and stages, never names or contents. Scans for the eval set are public or made by us.
- Nothing is pushed or released by me. I commit locally; the owner pushes and runs `make release`.

## Where 0.2.2 stands

| Item | State |
| --- | --- |
| Scanned PDFs / images | Flagged "needs OCR", not read |
| Indexing speed (NFR-PERF-04) | 5.8 pages/s on an M4 Pro, target 10, not met (compute-bound) |
| Time to first token, frame time (NFR-PERF-02, 07) | Never measured |
| 8 GB Mac | Never run; the main unmeasured spec item |
| Viewer on macOS 14 | Untested |
| `spawn_local` sites | 76 lines that mention `spawn_local` across 13 files in `apps/ui/src` (an earlier estimate said about 50) (`collection` 9, `ask` 11, `quick` 9, `main` 8, `settings` 8, `onboarding` 6, `viewer` 6, `models` 4, `thinking` 4, `compare` 4, `confirm` 3, `history` 2, `core` 2). Fuzzed, not read |
| Held-out quality | 0.2.1 numbers (precision 91%, answered 84%, false-premise 75%); not re-run for 0.2.2 |

## Order

Hardening first, because OCR changes the viewer and the source cards, and the fuzz should already cover them. The held-out run is last, because OCR changes the pipeline.

| Order | Item | Days |
| --- | --- | --- |
| 1 | B1. Read every `spawn_local` site | 2 |
| 2 | B2. Extend the fuzz: viewer, real citations | 2 |
| 3 | A1. Measurement scripts (`tests/manual/perf/`), first run on this Mac | 3 |
| 4 | A2. OCR crate, pipeline, cards, CLI and MCP | 8 |
| 5 | A3. Eval set with scans; OCR error rate; dev runs | 3 |
| 6 | A4. 8 GB Mac run, macOS 14 viewer check (need the machines) | 2 |
| 7 | B3. Held-out run once, quality table, release prep | 2 |

About 22 working days. Items 1 and 2 can ship alone as 0.2.3 if OCR slips; say so before starting item 4.

## B. Hardening

### B1. Read every `spawn_local` site

A task that finishes after its screen is gone must not touch that screen's signals or callbacks (0.2.2 found five of these by fuzz; the fuzz only finds what its mock exercises).

- Go through the 13 files above, one site at a time. For each: what does the task capture, what can be gone when it finishes, is it guarded by `core::Alive` (or a `StoredValue` alive flag where the closure must stay `Copy`)?
- Record the table (file, line, captures, verdict) in `docs/development/ui-task-audit.md`. A site that is safe because it captures nothing disposable is listed as safe with the reason.
- Fix the unsafe ones in the same style as 0.2.2. Build debug (`trunk build`) when a panic needs its file and line.
- Done when every site has a verdict and the fuzz is clean on seeds 1 to 6 with random delays.

### B2. Extend the UI fuzz

Today the mock returns empty citations, so the answer view with sources and the viewer on a real file are never exercised.

- `tests/manual/ui-fuzz-mock.js`: `ask_stream` returns answers with 1 to 4 citations (file, page, section, span), including a changed-file note; `document_view` (or the call the viewer uses) returns a passage for a text file, a PDF page and an unavailable file, each after a random delay.
- `tests/manual/ui-fuzz.js`: also open citations, change page, Esc, switch answer while the viewer loads, close during load.
- Run seeds 1 to 6, 300 steps, with lag; fix what appears; then run again after OCR (item 4), which adds a "recognised from a scan" state.
- Known limit stays stated: reproduced in a browser, not in the desktop app, unless a desktop reproduction is possible.

### B3. Held-out run, once

- Only after A is finished and the dev runs are settled. One run on the final candidate, Qwen3 8B, `--rerank`, Careful mode on, as for 0.2.1. Report all rows, including any that got worse, and the scanned subset separately (A3).
- Update the README quality table (a 0.2.3 column), `RELEASE.md`, the release notes and `eval-results.md`. The "list" opener from 0.2.2 gets its first measured result here only if the held-out questions contain such a question; if not, say so.

## A. Scans, measurements and the machines

### A1. Measurement scripts (NFR-PERF-02, 04, 07)

- `tests/manual/perf/`: cold start; time to first token with the model loaded and unloaded; indexing pages per second on a mixed collection (reuse `wm-eval --index-only`); frame time during streaming and indexing (WebView trace, 60 s).
- First run on this Mac (M4 Pro, 24 GB or more), results in `docs/development/performance.md` with each NFR marked met or not met. Indexing already known: not met at 5.8 pages/s.
- The same scripts are what runs on the 8 GB Mac (A4), so they must run from a built bundle with no dev tools.

### A2. OCR through Apple Vision

Design as in the 0.3 plan, item H, restated here so this document stands alone:

- A small separate FFI crate (the workspace forbids `unsafe`; this crate opts out with a documented reason). `VNRecognizeTextRequest`, accurate level, language correction off, automatic language detection on, Vision loaded with `dlopen`. CaptureMann's `crates/cm-render/src/ocr/apple.rs` is the model; copying keeps its Apache-2.0 notice and goes in `NOTICE`.
- Pipeline: a PDF page with no text layer, or an image (PNG, JPEG, HEIC, TIFF), is rendered, recognised and chunked like any other text. Scans are processed in the background after text documents, with progress and a per-file skip if recognition fails. The file keeps working if OCR is unavailable.
- Source cards and the viewer say "recognised from a scan"; the viewer shows the page image with the text selected where it can. The same flag is in `wisemann` output and the MCP tool results.
- Local only, no model download, no new network request (the network guard test must still pass unchanged).
- **First step is a spike, before any pipeline work:** run Vision on 10 real Vietnamese and 10 English scans and photos (skewed, low resolution, phone photos) and report the character error rate. The 2 Dec check was clean rendered text only. If the Vietnamese rate is too high, the card warning stays and the limit is documented in the release notes; a model-based recogniser is not a 0.2.3 promise. The spike's result goes to the owner before the crate is built, so the pipeline work is not wasted if the numbers say otherwise.
- More types (RTF, ODT, CSV, EPUB) are out unless time is left after A3, in that order.

### A3. Eval set with scans

- Add about 10 scanned documents (PDF scans and photographed pages), English and Vietnamese, with 2 to 3 questions each, to `eval/` as a separate subset, public-domain or made by us. Dev and held split as for the rest; the held part is run once in B3.
- Report: OCR character error rate per file, then answered, citation precision and "not found" on the scanned subset **separately** from the 0.2.1-comparable numbers, so the main table stays comparable.
- Indexing time with and without scans is measured, since OCR makes it slower.

### A4. The two machines

- **8 GB Mac** (the owner has one): run the A1 scripts, ask the questions of the dev set with the 4B model (the supported one there), record time, peak memory, and whether the app starts and stays up. The spec target is the onboarding-to-first-answer path in under 10 minutes, `RELEASE.md` checklist item "Manual pass on the floor machine". I need the machine and a window of about two hours.
- **macOS 14 viewer check**: the viewer (PDF.js in a WebView, text files, "Open in default app") on macOS 14. The owner needs a machine or a VM with macOS 14; I write the 10-step checklist and the owner reports results. If neither is available, the limit stays in the notes as it is today.

## Decisions needed from the owner

1. **Scope:** is OCR in 0.2.3 as described, or should the release ship the hardening alone and call OCR 0.3? (Recommendation: hardening in 0.2.3, with OCR if the spike's numbers are good.)
2. **Vision spike scans:** which 10 scans or photos to use (public ones, or yours; yours are deleted afterwards and only error rates are reported).
3. ~~Spec amendments~~ done 9 Dec 2026 (see Rules). If the Vision spike says OCR is not viable, FR-COL-08 is moved back to "not in the MVP" by the owner's decision.
4. **The English list openers** ("Any", "Are there") from 0.2.2: a language-specific rule shipped without approval. Keep or remove.
5. **8 GB Mac and macOS 14:** when each is available.

## Exit criteria

| | Must | Nice to have |
| --- | --- | --- |
| Every `spawn_local` site has a verdict; unsafe ones fixed | yes | |
| UI fuzz clean, seeds 1 to 6, with the viewer and real citations in the mock | yes | |
| Scanned PDFs and images indexed and cited, English | yes | Vietnamese at a documented error rate |
| "Recognised from a scan" on cards, viewer, CLI and MCP, en and vi | yes | |
| Held-out main numbers not below 0.2.1 (precision 91%, answered 84%, false-premise 75%, off-topic 100%) | yes | |
| Scanned subset reported separately | yes | |
| Performance numbers published, met or not met per NFR, on this Mac | yes | on the 8 GB Mac too |
| `make check`, `make deny` pass; network guard test unchanged | yes | |

If OCR cannot meet "must" (for example Vietnamese too error-prone and the owner declines English-only), 0.2.3 ships items B and A1 with OCR moved to 0.3.

## Release steps

Same as 0.2.2: version bump, changelog, release notes with the held-out table (numbers that got worse included), `RELEASE.md` checklist and measured table, `THIRD_PARTY_LICENSES.md` if `Cargo.lock` changed. I commit locally; the owner pushes, runs `make release`, tags, updates the tap and the website.

## Risks

- **Vision on real Vietnamese scans** is the open question (clean text reads exactly; skewed or photographed pages unknown). Mitigation: the spike comes first and decides.
- **OCR makes indexing slower** on a pipeline that already misses its speed target. Mitigation: scans run after text files, in the background, with a skip; the added time is measured and stated.
- **The main quality numbers can move** if OCR text enters the same collections as clean text. Mitigation: the scanned subset is separate; the main eval corpus has no scans, so its numbers should not change; the held-out run proves it.
- **Unsafe code** enters the workspace through the Vision crate. Mitigation: one small crate, documented reason, no other crate touches it.
- **Machine availability** (8 GB Mac, macOS 14) is outside my control. A4 can slip without blocking the code items; the notes say what was not tested.
- Dev set sizes are small (Vietnamese 12 questions, the scanned subset about 25): treat gaps under 2 questions as noise and say so.

## Not in 0.2.3

Accessibility pass and VoiceOver, the opt-in update check, an Intel build, MLX, Windows and Linux: all stay in 0.3 or later as in `release-plan-0.2-0.3.md`.
