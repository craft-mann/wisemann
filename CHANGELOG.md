# Changelog

## 0.2.2 (Dec 2026): fixes and stability

- **About: Send feedback.** A button in Settings, About opens the project's issue page (`github.com/craft-mann/wisemann/issues`) in your browser. The address is fixed in the app; WiseMann itself makes no request, and nothing is sent with it.
- **Fix: "Decode Error -3" is a GPU out-of-memory, now reported and retried as one.** When the GPU ran short of memory (the model plus other apps, or WiseMann indexing while answering), llama.cpp failed with a code the app showed as an internal error. It is now reported as "out of memory" with the existing advice to try a smaller model, and embedding, reranking and the start of an answer are retried once after a short pause, which hides a momentary shortage. The model tests no longer run all at once (`.config/nextest.toml`), which is what made `make check` fail now and then.
- **Fix: key presses and timers outliving their screen.** Rebuilding the Ask screen (switching collection, New chat, coming back from Settings) left two keyboard listeners on the window, and leaving AI models or onboarding left a 1.5 s timer running. Each one used values that no longer existed and panicked in the UI's WebAssembly ("reactive value that has already been disposed"), on every key press or every tick afterwards. They are now removed with their screen. Found while taking the 0.2.1 release screenshots; reproduced in a browser, not yet confirmed in the app.
- **Fix: leaving the Ask screen while an answer is being written.** The task that finishes the answer, the stage timer in the "thinking" card and its elapsed-seconds counter kept running after the screen was gone and wrote to values that no longer existed (the same panic). They now stop or skip the write when the screen has gone. Found with a random walk over the UI (`tests/manual/ui-fuzz.js`, seeds 1 to 4 and 6, about 1,800 steps, no panic left).
- **Fix: the collection screen used after it was closed.** Changing the strict-citations switch, renaming, adding sources, re-indexing or deleting a collection, then leaving the screen before the core replied, made the finishing task use values that no longer existed (the same panic). Creating a collection and cancelling the dialog before the reply did the same. These tasks now check that their screen is still shown. Found by running the random walk against a mock core whose calls answer after a random delay (`tests/manual/ui-fuzz-mock.js`); with it (collections, models, settings, agent access, confirmations, compare and saved conversations all answer after a delay), seeds 1, 2 and 5 run clean, about 900 steps.
- Internal: `wm-eval` reports the median seconds per stage (retrieve and rerank, read passages, write draft, verify and check); a real-model stress test (repeated questions, Stop at different points, models freed and reloaded, overlapping questions) runs in `make check`. Showing 4 passages instead of 6 was tried for speed and reverted (it lost answers); see experiment 13 in `docs/development/eval-results.md`.

## 0.2.1 (Dec 2026): more questions answered, Vietnamese included

- **More questions answered, more of them right.** On our held-out questions, answered went from 68% to **84%** (31 of 37) and correct cited answers from 24 to 29. Vietnamese went from 3 of 8 answered to **7 of 8**. Questions built on a false premise are refused 6 of 8 times (was 5 of 8); off-topic questions are still refused every time.
- **Contract questions that name the parties.** The search now reads a file's name together with each passage, so a question about "Fortrea" finds the passage that calls it "Service Recipient" in a file named `...fortrea...agreement`. Three contract questions that missed in 0.2.0 are answered.
- **Citations point at the right look-alike.** The answer model is told to cite the passage that itself states the fact, and a citation moves to the passage the search ranked first when the model named a far lower-ranked one that also holds the figure.
- Vietnamese advice from 0.2.0 corrected: keep Careful mode on. With it off, half of the Vietnamese answers cited the wrong passage and most false premises were answered.
- Internal: `wm-eval --no-check` measures the answer without the final check; `ulid` 3.
- Known limits: citation precision is **91%** (29 of 32), 1.7 points below 0.2.0 because more answers means more chances for a wrong citation (target 95%). False-premise refusals are 75% (target 90%). Answers take about 10 seconds (0.1.0: 6.5 s). Scanned PDFs have no text to mark (OCR is planned). The viewer is untested on macOS 14. The app is about 300 MB.

## 0.2.0 (Dec 2026): answers you can verify

- **Open at the passage, inside the app.** A citation's "Open at this passage" opens the file in a viewer over the Ask screen. PDFs open at the cited page with the passage marked (PDF.js, bundled, offline, about 1.4 MB, no network); other files (DOCX, XLSX, PPTX, Markdown, TXT, HTML, EML) open as the whole file scrolled to the cited passage, which is marked. If the file changed since it was indexed, you get the cited passage and a note, never stale text. Esc closes, arrow keys change page, "Open in default app" stays. New `wisemann document view <passage>` and a matching MCP tool give agents the passage's page, section and text.
- **Careful mode** (Settings, Privacy; on by default; also a switch in the Ask header). Before showing an answer WiseMann asks the model whether the cited passages really say it. Switch it off for faster answers that more often repeat a false premise in your question.
- **Fewer wrong answers.** Citation precision on our held-out questions went from 83% to 92%; questions that assume something false are refused in 5 of 8 cases instead of 1 of 8. Answers are checked against the question as well as the passage, figures in short answers must appear in the cited passage, and a right sentence under the wrong citation number is re-pointed instead of dropped. The answer model reads the 6 best passages.
- Chit-chat and off-topic messages get a plain "not found in your documents" with a hint about what WiseMann is for, in both languages.
- The version next to the logo opens About. Clicking a citation in History switches the right panel to Sources and shows it.
- The menu-bar icon is the owl as a template image (it was drawn as a white square).
- `make bundle-dev` builds a fast local bundle for testing (about 10 s when nothing changed); `make release` is unchanged.
- Known limits: Vietnamese gets more "not found" than English (3 of 8 answered on our held-out set, against 76% in English), mostly because Careful mode removes answers whose cited passage is wrong; with it off, half of the Vietnamese answers cite the wrong passage and most false premises are answered, so keep it on. Choosing the right Vietnamese passage is the next fix. Citation precision (92%) and false-premise refusals (62%) are still below our 95% and 90% targets; some contract questions miss because the passage with the figure is not among the 6 shown. Answers take about 9 to 10 s (0.1.0: 6.5 s). Scanned PDFs have no text to mark (OCR is planned). The viewer is untested on macOS 14. The app is about 300 MB.

## 0.1.0 (2 Dec 2026): first public release

First release. A free, offline macOS (Apple Silicon, 14+) assistant that answers from your own documents, with every answer cited.

- Collections of folders and files (picker or drag and drop), watched for changes; PDF, DOCX, XLSX, PPTX, Markdown, TXT, HTML, EML.
- Hybrid search with reranking, streaming cited answers, "not found" when nothing supports an answer, follow-ups, filters by file type and date, English and Vietnamese.
- Source cards with the cited span, open at the passage (opens the file; macOS Preview cannot jump to a page), copy or export an answer as Markdown.
- Compare: cited passages side by side, with amendments marked.
- History, quick-ask window (Option+Space), menu-bar icon, open at login.
- Models: built-in engine (llama.cpp on Metal) with download and verification, plus LM Studio and Ollama.
- `wisemann` command line and an MCP server, off until you switch agent access on; each app needs approval.
- No telemetry. The only network use is model downloads from an allow-list and the backends you configure.
- Big windows: pages keep a readable width and sit centred beside the sidebar (the chat column uses the design's 760 px reading width), and the comparison table is an even grid.
- The sources panel shows the answer whose citation you click; "Try different words" on not-found answers; Strict citations is a toggle button in the Ask header.
- The wait for an answer is now a card that shows what is really happening: waking the model (only when it was unloaded), searching, reading the passages (with the file names), then writing. Nothing shows for the first 300 ms, each step stays at least 600 ms, a calm note appears after 10 s (and a smaller-model hint after 30 s), Stop and Esc are always available, and the owl stays still with reduced motion. Per the design's Thinking states.
- Known limits: citation precision 89.7% (target 95%); questions with a false premise are often answered instead of refused; the bundle is 295 MB.
