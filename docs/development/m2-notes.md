# M2 notes: where the build differs from the spec

Written 30 Nov 2026 while building M2 (ingestion). Each item is a deliberate deviation or a gap; none is hidden.

## Built

- `wm-ingest`: parsers for PDF, DOCX, PPTX, XLSX, Markdown, text, HTML and EML; a chunker that never crosses a page, slide or section; a folder scanner; SHA-256. Fixture corpus in `fixtures/docs` (regenerate with `python3 fixtures/gen.py`).
- `wm-store`: collections, sources, files and passages; one transaction per file, so a crash leaves the last committed index intact (NFR-REL-02).
- `wm-daemon`: background indexer (one sync at a time), FSEvents watcher through `notify` with a 2 s debounce, resume at start.
- Nine actions through the one action layer, each with CLI and MCP: `collection list|create|rename|delete|reindex|files`, `source list|add|remove`. Adding or deleting needs on-screen confirmation for agents (Confirm tier); listing files and sources is Read content.

## Deviations from the spec

| Spec says | Built | Why | Revisit |
| --- | --- | --- | --- |
| `pdfium-render` for PDFs | `lopdf` (pure Rust) | Works with no native library, so the whole pipeline is testable today. Text quality on complex layouts is lower than pdfium. | Spike S2, before M5. Keep `lopdf` as the fallback. |
| Passage text lives in LanceDB | Passage text is stored in SQLite (`passage.text`, migration 0003) | Embeddings and LanceDB arrive in M3 and M4; M2 needs somewhere to keep the text so locations can be tested. | M4 decides whether SQLite FTS5 stays as the keyword index. |
| Durable job queue (`job` table) | The `file.status` column is the queue: `queued` and `indexing` rows are picked up again at start | A separate table would duplicate state that already lives on each file. Same guarantee: restart resumes. | Add `job` rows in M3 for model downloads, which have no file to hang state on. |
| Security-scoped bookmarks | **Not built** | Needs Objective-C calls (`NSURL` bookmark data), so a dedicated crate that opts out of `unsafe_code = "forbid"`, and a real sandboxed run with the folder picker to prove it. | Next task, before M5. |

## Known gap that matters

In the sandboxed app, the daemon can only read folders the user picked in the system dialog, and only for the current run until bookmarks exist. So `wisemann source add <path>` works against a headless `wm-daemon` (and in tests), but against the sandboxed app it will report `PERMISSION_DENIED` for folders the user did not pick. Plan: the UI picker creates the source and its bookmark; the CLI and MCP can add a path that is already covered by a bookmark, or ask the app to show the picker.

## Behaviour worth knowing

- Hidden files and folders (a leading dot) and symlinks are skipped.
- If a source folder is missing (an unplugged drive), the index is kept, not wiped.
- Files that failed are not retried on every change, only when they change or on `collection reindex`.
- A touched file with identical bytes keeps its passages (hash check), so saving without changes costs nothing.
