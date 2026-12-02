# Release plan: 0.2 and 0.3

Written 2 Dec 2026, after 0.1.0. Owner: Trung Tran. The public roadmap on the CraftMann website is a short version of this page. Requirement IDs come from `specs/02-mvp-functional-technical-spec.md`; nothing here changes the spec until a task says "amend the spec".

## How we decide a release is done

- Each release has **exit criteria** that are measured, not felt. A criterion that is not met is either fixed or moved out of the release in writing (changelog "Known limits"), never quietly dropped.
- Quality numbers come from `wm-eval` on the same fixed set, run before the release and pasted into the release notes, including the ones that got worse.
- The rules in `CLAUDE.md` still hold for every task: action, CLI, MCP tool and UI land together; both languages; no telemetry; logs never hold document text.

## Where 0.1.0 stands (the baseline)

| Measure | 0.1.0 | Target |
| --- | --- | --- |
| Citation precision (NFR-QUAL-01) | 89.7% | 95% |
| Off-topic questions answered "not found" | 30 of 30 | 90% |
| False-premise questions answered "not found" | 40% | 90% |
| Bundle size (NFR-PERF-06) | 295 MB (DMG 117 MB) | 60 MB, now treated as a stretch goal |
| Retrieval, 100k passages (NFR-PERF-03) | p95 47 ms, reranker not counted | 400 ms |
| Startup, idle memory | about 170 ms, 114 MB | 1.5 s, 250 MB |
| Time to first token, indexing pages per second, frame time | not measured | 2.5 s, 30 pages per second, 32 ms |

---

## 0.2: answers you can trust and verify

**Theme.** The promise is "every answer cited". 0.2 makes the citations right more often, lets the reader check one in a click, and makes the download smaller.

### 0.2 exit criteria

1. Citation precision at least 95% on the new evaluation set (below), on the default model.
2. Not-found correctness at least 90% on both off-topic and false-premise questions.
3. Clicking a citation opens the document at the cited page, in the app, with the passage highlighted, for every file type we parse.
4. Bundle at most 160 MB (DMG at most 70 MB). The 60 MB spec target stays open for later.
5. No regression: the 0.1.0 test suite, the network guard test and the idle-memory and startup numbers still pass.

### Work items

**A. Evaluation set beyond SQuAD (do first; everything else is measured with it).**
- Build the 150-question set the spec already describes (§ testing, `eval/`): 100 answerable with a gold passage, 50 unanswerable, 30 in Vietnamese, over a public corpus of contracts and policies (for example public sample agreements, a public employee handbook, public procurement and regulatory documents; licences checked, only redistributable files kept in `eval/`, the rest fetched by `eval/fetch.sh`).
- Split the unanswerable half in two so the numbers mean something: *off-topic* (nothing in the corpus) and *false-premise* (right topic, wrong detail, for example "what is the 2027 leave policy" when only 2025 exists).
- `wm-eval` prints every failing case (question, answer, cited passage, verdict) so failures can be read by hand. Fix the harness gap noted in `m4-notes.md`.
- Fix the seed and the sample, record the numbers per release in `docs/development/eval-results.md`, and make the run reproducible with one command.
- Done when: a baseline for 0.1.0 is recorded on the new set and the failures are categorised (wrong passage, right passage but unsupported sentence, answered a false premise, split clause).

**B. Citation precision and false premises (FR-ASK-03/04, NFR-QUAL-01/02).**
Try in this order and keep only what the eval says helps; each step is one measured experiment:
1. Verifier at clause level: split "…, but …" sentences and check each clause, so a half-supported sentence is cut back to its supported half (the failure described in `m4-notes.md`).
2. A second, short check by the answer model: "does this passage answer this exact question?" for the false-premise case, run only when the first check is borderline so the cost is small.
3. Prompt change: the answer must restate the premise it relies on ("According to [1], the 2025 policy…"), which makes a mismatch visible to the verifier.
4. Retrieval: rerank candidates before they reach the model (already built) with the candidate count tuned on the new set; try a smaller passage size for dense legal text.
5. Larger default model on Macs with enough memory (the spec's targets were set for a 14B model). Only if the steps above fall short, and only with the memory and speed cost shown next to the gain.
- Done when: criteria 1 and 2 hold on a fresh run, and the known-limits line in the changelog is updated or removed.

**C. In-app viewer, "open at the page" (FR-ASK-06).**
- Replaces "opens the file in Preview", which cannot jump to a page.
- **Spike first (about one day, written up in `spikes.md`):** can the WebView show a PDF at a given page with a highlighted passage? Candidates: (a) the system PDF view with a `#page=N` fragment (zero size, may not jump or highlight in a Tauri WebView); (b) PDF.js bundled with the app (Apache-2.0, about 3 MB, full control of page, zoom, highlight; adds a third-party notice); (c) rendering pages ourselves in the core (heavier). Pick (a) only if it jumps and we can overlay the highlight; otherwise (b).
- Other types: DOCX, PPTX, XLSX, HTML, EML, Markdown and text open in a reading view of the extracted text, scrolled to the cited passage with the span highlighted (the highlight code already exists for source cards). Slides and sheets show the slide or sheet name.
- Behaviour: opens beside the answer (or as a panel), keyboard reachable, Esc closes, next and previous citation without leaving the viewer, "Open in the original app" stays as a button. The viewer reads the file only; if the file changed since indexing it says so and does not show stale text (same rule as the cards).
- New action `document_view` (tier: Read content) with CLI `wisemann document view <id> --page N` returning the page text and span, and the matching MCP tool, so agents get the same thing. Both languages for every string; screens added to the sweep script (`tests/manual/ui-sweep.js`).
- Done when: criterion 3 passes on one file of each type in `fixtures/docs`, and VoiceOver reads the viewer's page and the highlighted passage.

**D. Smaller bundle (NFR-PERF-06).**
- Fold `wm-daemon` into the app binary (a `--daemon` flag on the same executable, as the CLI already can talk to the app's socket). Removes the second copy of the engine libraries; estimated saving about 150 MB.
- Keep headless use working: `wisemann` and `wm-mcp` must still reach a daemon when the app is closed (the app, started with `--daemon`, or the LaunchAgent). Update the Homebrew cask `binary` stanza, `packaging/macos/*.sh`, `verify-release.sh` and the docs.
- Amend the spec: NFR-PERF-06 becomes "at most 160 MB, 60 MB stretch", with the reason (the engine and its Metal kernels).
- Look at what else is large (`du` of the bundle, embedded model helpers, the 1.2 MB licences file is fine) and cut only what is safe.
- Done when: criterion 4 and 5, a signed and notarized build opens, indexes and answers, and `brew install` still links the CLI.

### 0.2 order and effort (one person, working days)

| Order | Item | Days | Why this order |
| --- | --- | --- | --- |
| 1 | A. Evaluation set and failure printout | 4 | Everything after is measured with it |
| 2 | C. Viewer spike | 1 | Decides the viewer's size and licence before building |
| 3 | B. Precision experiments (steps 1 to 4) | 6 | Biggest risk; start early, stop when the numbers say so |
| 4 | C. Viewer build, action, CLI, MCP, UI | 6 | Independent of B; can overlap |
| 5 | D. Fold the daemon, repackage | 3 | Touches packaging; do after the features settle |
| 6 | B step 5 only if needed, then regression, signing, release | 4 | Release `0.2.0` |

About 24 working days. If B's steps 1 to 4 reach the targets, step 5 is skipped.

### 0.2 risks

- **Precision may not reach 95% with the 8B model.** Mitigation: step 5, or ship 0.2 with the measured number and an honest limit; do not tune on the test set (keep a held-out third of the questions that no experiment sees).
- **The PDF page jump may not work in the system view.** Mitigation: the spike; PDF.js is the fallback and its cost (size, notice, an offline check that it makes no requests) is accepted in advance.
- **Folding the daemon changes how the CLI finds it.** Mitigation: keep the socket path and the approval flow as they are; the parity and e2e tests must pass unchanged.

---

## 0.3: ready for everyone, with scanned documents

**Theme.** The numbers we have not yet measured, a real accessibility check, one convenience (updates) and the most requested file type (scans).

### 0.3 exit criteria

1. Time to first token, indexing speed and frame time measured on a reference Mac and a floor Mac (8 GB), published in `docs/development/performance.md` and the release notes, with each NFR marked met or not met.
2. A recorded VoiceOver pass and a keyboard-only pass over every screen, with every blocking problem fixed.
3. Scanned PDFs and images of text are indexed and cited like any other document, in English and Vietnamese.
4. If the update check ships, it is off until the user turns it on, and the network guard test shows it as the only new outbound request.

### Work items

**E. Measure and publish performance (NFR-PERF-02/04/07, floor machine).**
- Scripted run (`tests/manual/perf/`): cold start, time to first token with the model loaded and unloaded, indexing pages per second on a mixed 1,000-file collection, frame time during streaming and indexing (WebView performance trace, 60 s).
- Run on the reference Mac and on the owner's 8 GB Mac (a real machine; limiting memory on a bigger one is not equivalent). The owner confirmed one is available on 2 Dec 2026; the 0.3 work asks for it when the scripts are ready.
- Fix what misses by a wide margin; document what misses narrowly. The spec is amended where a target proves unrealistic, with the measurement as the reason.

**F. Accessibility pass (NFR-A11Y-01).**
- Written script of tasks (add a folder, ask, open a citation, compare, change a setting, quit) done with VoiceOver on and with the keyboard only; record issues in a table, fix in the order: blocks a task, confusing, cosmetic.
- Focus order, focus return after dialogs and the viewer, live-region announcements for the thinking states and for "not found", reduced motion, increased contrast, text size.
- Add the findings that can be automated (labels, roles, focus traps) to the UI sweep so they stay fixed.

**G. Opt-in update check (confirmed in by the owner, 2 Dec 2026).**
- Settings > General: "Check for updates" switch, **off by default**. When on, at most once a day, one request to the GitHub releases API for this repository, no identifiers, no version or system data beyond what the HTTPS request itself carries. Shows "WiseMann X is available" with a link; never downloads or installs by itself.
- The host goes into the `net` allow-list with a comment; the network guard test is updated so it still fails on any other request. Spec amended (NFR-PRIV-01 names this exception) and the privacy text in the README, Settings > Privacy and `SECURITY.md` updated.
- Homebrew users are told to use `brew upgrade` instead.

**H. Scanned documents and more file types (OCR).**
- Use Apple's Vision framework, so no model download or extra size is needed and recognition stays on the device. CaptureMann already has this (`crates/cm-render/src/ocr/apple.rs` in `craft-mann/capturemann`: `VNRecognizeTextRequest` at the accurate level through `objc2` messages, Vision loaded with `dlopen`, language correction off, automatic language detection on). Reuse its approach in a small separate FFI crate here (the workspace forbids `unsafe` elsewhere; this crate opts out with a documented reason, as CaptureMann's does); copying the file keeps its Apache-2.0 notice.
- **Vietnamese, checked 2 Dec 2026** on this Mac (macOS 26.6.2, Vision request revision 3): the supported-languages list includes `vi-VT`, and a synthetic line with full tone marks was read back exactly with automatic detection, with `vi-VN` and with `en-US`. Limits of that check: clean rendered text, not scans, and not macOS 14. The work therefore (1) runs the same check on macOS 14 and on real scans and photos, with a character-error rate on the new eval set's scanned files, and (2) keeps the card warning "recognised from a scan" until those numbers are in the release notes. CaptureMann had not measured Vietnamese either (its 0.3.2 plan lists it as a question to settle).
- Pipeline: a PDF page with no text layer, or an image file (PNG, JPEG, HEIC, TIFF), is rendered and recognised; the recognised text is chunked like any other, and cards say "recognised from a scan" so the reader knows the text may contain mistakes. The viewer from 0.2 shows the page image with the text selected where it can.
- Indexing time goes up; scans are processed in the background after text documents, with progress and a per-file skip if recognition fails.
- Evaluation: add 10 scanned documents to the set and report precision on them separately.
- More types if time allows, in this order: RTF, ODT, CSV, EPUB.

### 0.3 order and effort

| Order | Item | Days |
| --- | --- | --- |
| 1 | E. Measurement scripts and first run | 4 |
| 2 | H. OCR crate, pipeline, cards, eval | 8 |
| 3 | F. Accessibility pass and fixes | 5 |
| 4 | G. Update check | 2 |
| 5 | E. Fix what missed, rerun, publish; release `0.3.0` | 4 |

About 23 working days.

### 0.3 risks

- **The 8 GB Mac may be slower than the spec assumes.** The small model is the supported one there; if a target is missed, the release notes say by how much and the spec is amended with the measurement.
- **OCR quality on real Vietnamese scans.** Clean text reads perfectly; skewed, low-resolution or photographed pages are the open question. If the character-error rate is too high, the card warning stays and the limit is documented; a model-based recogniser is a later option, not a 0.3 promise.
- **Update check versus the privacy promise.** It is the only item that touches it; it stays off by default, and the privacy text and the network guard test change in the same commit.

---

## After 0.3 (not planned, listed so nobody asks)

MLX engine behind the same `Engine` trait, an Intel build, Windows and Linux, and a Mac App Store build (which brings back the sandbox and security-scoped bookmarks, see the spec's packaging section). Each is large and serves fewer people than the items above.

## What we publish on the website

The website shows only the themes, the exit criteria in plain words, and "Later". Dates are not promised; each release page links to its notes with the measured numbers.
