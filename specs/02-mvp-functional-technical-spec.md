# WiseMann MVP — Functional & Technical Spec

Version 0.1 · 30 Nov 2026 · Owner: Trung Tran

## Scope

MVP 0.1.0 is a signed, notarized macOS app for Apple Silicon. One person adds folders of documents, asks questions, and gets answers in which every claim cites the passage it came from. Everything runs on the Mac, offline after the first model download.

**Platform.** macOS 14 Sonoma or later, Apple Silicon (M1 or newer) only, at least 16 GB of memory recommended and 8 GB supported with the small model. No Intel build, no Windows or Linux in the MVP.

**Inputs for Claude Code.** Build the UI from the design canvas WiseMann — App Designs and the WiseMann design system. The code package `wisemann-design.zip` goes into the repo as `design/`, with its `CLAUDE.md` at the root. This spec is the source of truth for behaviour; the canvas is the source of truth for layout and copy.

| In the MVP | Not in the MVP |
| --- | --- |
| Welcome, model setup, first collection (onboarding) | Windows, Linux, Intel Macs |
| Collections of local folders and files, watched for changes | Cloud connectors (OneDrive, Google Drive, Confluence) |
| PDF (with text layer), DOCX, XLSX, PPTX, Markdown, TXT, HTML, EML (**amended 15 Dec 2026**: RTF, ODT, CSV and EPUB from 0.2.4) | OCR of scanned pages (flagged only; **amended 9 Dec 2026**: planned for 0.2.3 through macOS Vision, see FR-COL-08) |
| Hybrid search, reranking, cited answers, “not found” | Job templates and community gallery |
| Compare two cited passages side by side | Local OpenAI-compatible HTTP API (MCP server and CLI **are** in the MVP, see `04-agent-interface.md`) |
| History of questions and answers | Sharing collections over the network |
| Built-in engine (llama.cpp on Metal) plus LM Studio and Ollama as optional engines | Encrypted index at rest (designed for, shipped in v1) |
| Model download, load, unload, remove | Fine-tuning, image or audio input |
| Settings: theme, language (English, Vietnamese), privacy, shortcuts, about | Auto-update (manual “Check for updates” link only) |
| Export an answer with citations to Markdown | Export to Word or PDF |
| CLI `wisemann` and MCP server `wm-mcp` over one action layer; agent access off by default (`04-agent-interface.md`) | |

## Functional requirements

Each requirement has an ID that tests and commits reference (`FR-ASK-03`). “Screen” names the canvas artboard it is drawn on. Acceptance criteria are what an automated or manual test checks.

### Onboarding

| ID | Requirement | Acceptance criteria | Screen |
| --- | --- | --- | --- |
| FR-ONB-01 | First launch shows Welcome; later launches open the last collection. | A fresh profile shows Welcome; after setup, relaunch opens Ask on the last collection. | Welcome |
| FR-ONB-02 | Language can be switched on Welcome (English, Tiếng Việt) and applies immediately. | Switching re-renders all text without restart; choice persists. | Welcome |
| FR-ONB-03 | Detect chip, unified memory, Metal support and free disk. | Values match `sysctl hw.model`, `hw.memsize`, `MTLCreateSystemDefaultDevice`, and free space on the data volume. | Pick models |
| FR-ONB-04 | Recommend one answer model and the search model for the detected memory (rules in Models section); mark models that will run slowly. | Recommendation follows the rule in the Models section (largest model whose memory estimate fits 80% of the Metal budget). Models over that show “runs slowly”; models over the budget can't be chosen. | Pick models |
| FR-ONB-05 | “Connect LM Studio or Ollama instead” skips the download and probes the engine. | Reachable engine lists its models; unreachable shows the unreachable state. | Pick models, Models: unreachable |
| FR-ONB-06 | Download runs in the background while the user creates the first collection. | Progress, pause and resume work; indexing starts before the answer model finishes downloading. | First collection |
| FR-ONB-07 | “Start asking” is enabled once one folder is added; Ask shows a model-missing state until the answer model is ready. | Asking before the model finishes shows the “No model loaded” banner. | Ask: no model |

### Collections and indexing

| ID | Requirement | Acceptance criteria | Screen |
| --- | --- | --- | --- |
| FR-COL-01 | Create, rename, delete collections. Delete removes the index and history for it, never the user's files. | After delete, source files are untouched (checksum test); index folder is gone. | Collection: delete |
| FR-COL-02 | Add folders (recursive) and single files to a collection via picker or drag and drop. | Dropping a folder on any window adds it to the current collection. | Collection, First collection |
| FR-COL-03 | Supported types: PDF with text, DOCX, XLSX, PPTX, MD, TXT, HTML, EML. **Amended 15 Dec 2026:** from 0.2.4 also RTF, ODT, CSV (and TSV) and EPUB; RTF bytes outside `\\u` are read as Windows-1252, a CSV row is one passage with a tab between cells, an EPUB is read in spine order with headings as sections. Others are listed as “not supported”. **Amended 9 Dec 2026:** from 0.2.3, scanned PDF pages and images (PNG, JPEG, HEIC, TIFF) are supported through OCR (FR-COL-08). | Each type in the fixture set yields text and page or section locations. | Collection: errors |
| FR-COL-04 | Watch folders; re-index only files whose size, mtime or hash changed; drop removed files from the index. | Editing one file re-indexes that file only (log shows 1 job). | Collection |
| FR-COL-05 | Show per-source status: Updating, Up to date, needs OCR (pages with no text; **amended 9 Dec 2026:** from 0.2.3 only when recognition is unavailable or failed for that file), Couldn't read (with reason and fix). | Password-protected PDF, locked file and unsupported file each show the right badge and fix text. | Collection: errors |
| FR-COL-06 | Indexing progress: files done/total, current file and page; indexing never blocks asking. | Questions during indexing answer from the last committed index. | Collection |
| FR-COL-07 | Show collection stats: files, passages, types, last updated. | Numbers match the database. | Ask: empty |
| FR-COL-08 | **Added 9 Dec 2026, planned for 0.2.3.** OCR. A PDF page with no text layer, and an image file (PNG, JPEG, HEIC, TIFF), is rendered and recognised on the device with Apple's Vision framework (accurate level, automatic language detection, English and Vietnamese), and the text is chunked like any other. Scans are processed in the background after text documents, with progress, and a file whose recognition fails is skipped with `needs_ocr` and a reason, never blocking the rest. Passages from recognition are marked `recognised` and their source card, the viewer, the CLI `PassageCard` and the MCP result say “recognised from a scan”, because the text may contain mistakes. No model download, no network. | Fixture scanned PDF and photo yield passages with page locations; each such passage has `recognised = true` and the card shows the label in English and Vietnamese; with Vision unavailable the file shows needs OCR and the rest of the collection indexes; the socket-recording test (NFR-PRIV-01) records nothing new. | Collection, Ask: sources |

### Ask and answers

| ID | Requirement | Acceptance criteria | Screen |
| --- | --- | --- | --- |
| FR-ASK-01 | Ask a question in the composer; Enter sends, Shift+Enter adds a line. | Keyboard behaviour as stated. | Ask |
| FR-ASK-02 | Answers stream token by token; Stop cancels within 300 ms. | Cancel leaves a partial answer marked “stopped”. | Ask: streaming |
| FR-ASK-03 | Every factual sentence carries at least one citation to a retrieved passage. Citation numbers map to source cards. | Eval set: ≥95% of answer sentences have a valid citation. | Ask |
| FR-ASK-04 | Strict citations (default on): a sentence whose citation fails verification is removed; if nothing remains, show “Not found in your documents”. | Questions with no answer in the fixture corpus return not found, never invented text. | Ask: not found |
| FR-ASK-05 | Source panel shows each cited passage with file, page or section, and the cited span highlighted. Clicking a citation selects its card. | Highlight matches the stored span offsets. | Ask |
| FR-ASK-06 | “Open at this passage” opens the file in its default app (PDF at the page via Preview). | PDF opens on the cited page. | Ask |
| FR-ASK-07 | Filters by file type and date range narrow retrieval. | Filtered question never cites a file outside the filter. | Ask |
| FR-ASK-08 | Follow-up questions in the same thread use the previous question and answer as context. | “And the second one?” resolves against the prior answer. | Ask |
| FR-ASK-09 | Answer language follows the question language (English or Vietnamese), whatever the document language. | Vietnamese question over English contracts answers in Vietnamese with citations. | Tiếng Việt · Ask |
| FR-ASK-10 | Errors (out of memory, engine unreachable) show the error banner with actions, never a raw message. | Simulated OOM shows “Try again” and “Use smaller model”. | Ask: out of memory |
| FR-ASK-11 | Copy answer (Markdown with footnote citations) and Export to a `.md` file. | Exported file lists each source with file path and location. | Ask |

### Compare

| ID | Requirement | Acceptance criteria | Screen |
| --- | --- | --- | --- |
| FR-CMP-01 | “Compare side by side” opens the cited passages of an answer in columns (2–3), with a model-written one-line summary and an aspect table. | Summary and table cells each cite their passage. | Compare |
| FR-CMP-02 | Text removed by a later document (amendment) is shown struck through when the model identifies it, with its citation. | Fixture amendment case renders deleted clause struck through. | Compare |

### History

| ID | Requirement | Acceptance criteria | Screen |
| --- | --- | --- | --- |
| FR-HIS-01 | Every question, answer, citations and model used are saved locally, grouped by day. | History survives restart. | History |
| FR-HIS-02 | Search history by question text. | Search returns matches in under 100 ms for 10,000 entries. | History |
| FR-HIS-03 | Opening an item restores the thread and its sources, flagging citations whose file has changed since. | Changed source shows “file changed since this answer”. | History |

### Models

| ID | Requirement | Acceptance criteria | Screen |
| --- | --- | --- | --- |
| FR-MOD-01 | Engine choice: Built-in, LM Studio, Ollama. | Switching engine re-lists models and keeps collections usable. | Models |
| FR-MOD-02 | List installed models with role (answer, search), size, measured speed, status; load, unload, remove. | Remove frees disk; loaded model shows memory in use. | Models |
| FR-MOD-03 | Catalog of recommended models with download, pause, resume, checksum verification. | Corrupted download fails verification and is deleted. | Models, First collection |
| FR-MOD-04 | Engine unreachable state with address field and “Switch to built-in engine”. | Matches screen; switching works if a built-in model exists. | Models: unreachable |

### Settings

| ID | Requirement | Acceptance criteria | Screen |
| --- | --- | --- | --- |
| FR-SET-01 | Theme: Light, Dark, System (follows macOS). | System follows a live macOS appearance change. | Settings |
| FR-SET-02 | Language: English, Tiếng Việt. | All strings come from Fluent files; no hard-coded text. | Settings |
| FR-SET-03 | Open at login; menu bar icon with global shortcut ⌥ Space to ask from anywhere. | Shortcut opens a small ask window over any app. | Settings |
| FR-SET-04 | Privacy: strict citations, network access, anonymous usage data (off, and not implemented in MVP beyond the switch), delete all indexes and history. | With network off, no socket is opened except to localhost engines (verified by test). | Settings: privacy |
| FR-SET-05 | Keyboard shortcuts list as drawn. | Each shortcut works. | Settings: shortcuts |
| FR-SET-06 | About: version, licences, links. | Version matches the bundle. | Settings: about |
| FR-SET-08 | **Added 15 Dec 2026, planned for 0.2.4 (approved by the owner on 2 Dec 2026).** Check for updates: a switch in Settings › Privacy, **off by default**. When on and network access is allowed, WiseMann asks GitHub for the newest release of this project when the app opens or Settings is shown, at most once a day, and shows a notice with a link to the release page when it is newer than the running version. One GET to `https://api.github.com/repos/craft-mann/wisemann/releases/latest`, no identifiers, no version or system data beyond what the HTTPS request itself carries (the `User-Agent` names the app and version, which GitHub requires). It never downloads or installs; Homebrew users are told to run `brew upgrade`. The action `update_status` (Free tier, CLI `wisemann update`, MCP tool) returns the cached result and, with the switch off, contacts no one. | With the switch off, a socket-recording run shows no request and `update_status` reports `enabled: false`; with it on, exactly one request to the URL above, repeated no sooner than 24 hours later; any other GitHub URL, a plain-HTTP URL or another port is refused by the allow-list test; a release newer than the bundle shows the notice. | Settings: privacy; banner |

## Non-functional requirements

Targets are measured on the reference machine, a MacBook Pro M3 Pro with 18 GB, unless stated; the floor machine is a MacBook Air M1 with 8 GB.

| ID | Area | Target |
| --- | --- | --- |
| NFR-PERF-01 | Cold start to interactive window | ≤ 1.5 s (models load lazily after the window shows) |
| NFR-PERF-02 | Time to first answer token (Qwen3 14B Q4, model already loaded) | ≤ 2.5 s for a question over a 1,000-file collection |
| NFR-PERF-03 | Retrieval latency (hybrid search + rerank, top 8 passages) | ≤ 400 ms at 100,000 passages |
| NFR-PERF-04 | Indexing throughput (text PDFs, embeddings on Metal) | **Amended 9 Dec 2026:** ≥ 5 pages/s on the reference machine (measured 5.8 pages/s on an M4 Pro, 7 Dec 2026, with `wm-eval --index-only`: embedding is compute-bound at about 7,000 tokens/s and two speed-ups gained 5% or cost twice the memory); the floor-machine figure is set from the 0.2.3 measurement. The original ≥ 30 pages/s reference and ≥ 10 pages/s floor remain stretch goals. |
| NFR-PERF-05 | Idle memory with no model loaded | ≤ 250 MB |
| NFR-PERF-06 | App bundle size, without models | **Amended 9 Dec 2026:** ≤ 300 MB (60 MB is a stretch goal). The app and the headless `wm-daemon` each embed llama.cpp with its Metal kernels and LanceDB; the daemon stays a separate binary (owner decision, 0.2.0). Measured about 297 MB (DMG 123 MB). |
| NFR-PERF-07 | UI frame time while streaming and indexing | No frame over 32 ms in a 60 s trace |
| NFR-QUAL-01 | Citation precision on the evaluation set | ≥ 95% of citations point to a passage that supports the sentence |
| NFR-QUAL-02 | Not-found correctness | ≥ 90% of unanswerable questions return not found |
| NFR-QUAL-03 | OCR accuracy (**added 9 Dec 2026**) | Character error rate on the scanned subset of the evaluation set, measured and published per language (English, Vietnamese). No pass mark until a first measurement exists; the “recognised from a scan” label stays until numbers are published. |
| NFR-REL-01 | Crash-free sessions | ≥ 99.5% in beta (local crash log the user can export; nothing sent) |
| NFR-REL-02 | Index integrity | A crash during indexing never corrupts the committed index; restart resumes the job |
| NFR-PRIV-01 | Network | No outbound connection except model downloads from the catalog hosts, user-configured localhost engines and, only if the user turns on "Check for updates" (FR-SET-08, **amended 15 Dec 2026**), one request a day to the GitHub releases address of this project. Verified by an integration test that records sockets. OCR (FR-COL-08) runs on the device through the system Vision framework and adds no outbound connection. |
| NFR-PRIV-02 | Data location | All data under the app's Application Support folder (path in the Security section); user documents are never copied, only read |
| NFR-PRIV-03 | Telemetry | None in MVP. No analytics SDK in the dependency tree (CI check). |
| NFR-A11Y-01 | Accessibility | Every action reachable by keyboard; VoiceOver labels on all controls; WCAG AA contrast (already met by the design tokens) |
| NFR-I18N-01 | Localisation | English and Vietnamese complete; every string from Fluent; layouts tolerate +30% text length |
| NFR-PRIV-04 | Agent access | Off by default; no agent or CLI call succeeds until the user turns it on; no document text in logs (`04-agent-interface.md`) |
| NFR-PERF-08 | CLI latency | `wisemann status` ≤ 100 ms against a running daemon |
| NFR-SEC-01 | Supply chain | `cargo deny` (licences, advisories) and `cargo audit` pass in CI; model files verified by SHA-256 |

## Architecture

```mermaid
flowchart TB
  subgraph WV["WebView (WKWebView), bundled assets only"]
    UI["Leptos UI<br/>routes, components, Store"]
    DS["Design system<br/>wm-* CSS, fonts, icons"]
    FL["Fluent strings<br/>English, Tiếng Việt"]
  end
  subgraph CORE["Rust core (native)"]
    APP["wm-app<br/>commands, events, menu bar, shortcuts"]
    ING["wm-ingest<br/>parse, chunk, embed, watch folders"]
    MOD["wm-models<br/>catalog, download, hardware, memory estimate"]
    ST["wm-store<br/>SQLite, migrations, durable job queue"]
    RET["wm-retrieve<br/>hybrid search, RRF, rerank, filters"]
    ANS["wm-answer<br/>prompt, stream, verify citations"]
  end
  subgraph FILES["Your files"]
    F1["Folders and files<br/>read-only, bookmarked"]
    F2["FSEvents<br/>change notifications"]
  end
  subgraph DATA["Local data"]
    D1["wisemann.db<br/>SQLite, WAL"]
    D2["index/<br/>LanceDB: vectors + FTS"]
  end
  subgraph ENG["Engines"]
    E1["llama.cpp on Metal<br/>answer, embed, rerank"]
    E2["LM Studio, Ollama<br/>optional, localhost only"]
  end
  WV <-->|Tauri commands and events| CORE
  FILES -->|read| CORE
  CORE <-->|read and write| DATA
  CORE <-->|infer| ENG
```

One signed app process. The UI never touches files, models or the network; it only calls core commands. Those commands are thin adapters over `wm-core` actions, which the CLI and MCP server also use (`04-agent-interface.md`). The only outbound traffic is model downloads from Hugging Face, made by `wm-models` and gated by the network setting.

### Stack

| Layer | Choice | Version to pin |
| --- | --- | --- |
| App shell | Tauri | 2.12.x |
| UI | Leptos (client-side rendering), built with Trunk to WASM | 0.8.x (not 0.9 beta) |
| Async runtime | tokio (multi-thread) | 1.x |
| Inference | `llama-cpp-2` (llama.cpp bindings), Metal enabled by default on Apple Silicon | 0.1.15x, pinned exactly; bump deliberately |
| Vector and keyword search | `lancedb` (embedded, vector + full-text + hybrid) | 0.40.x |
| Relational store | `sqlx` with SQLite, WAL (our own small migration runner on `PRAGMA user_version`, no sqlx macros) | 0.9.x (0.8 bundles a SQLite with an open advisory) |
| Parsing | `pdfium-render` (PDF text and page layout, bundled `libpdfium` arm64), `docx-rs`, `calamine` (XLSX), `quick-xml` (PPTX), `pulldown-cmark`, `scraper` (HTML), `mail-parser` (EML) | latest stable at M2 |
| File watching | `notify` with the FSEvents backend, 2 s debounce | 7.x |
| Localisation | `fluent-bundle` and `fluent-templates` | latest stable |
| Logging | `tracing` with a rolling file appender | 0.1.x |
| macOS APIs | `objc2` family (`objc2-foundation`, `objc2-app-kit`), `metal` | latest stable |

Pin exact versions in `Cargo.lock`, commit it, and upgrade in dedicated pull requests that re-run the eval and performance suites.

### Workspace layout

```
wisemann/
  CLAUDE.md                 rules for Claude Code (engineering + UI)
  design/                   design package: tokens, components.css, icons, fonts, i18n
  Cargo.toml                workspace
  apps/
    desktop/                Tauri app (composition root): commands, events, menu bar, entitlements, icons
    ui/                     Leptos app (Trunk), components per canvas screen
  crates/
    wm-types/               shared payload types (native + wasm)
    wm-core/                actions, queries, tiers, error codes, events, registry
    wm-ipc/                 JSON-RPC over the local socket (server + client)
    wm-i18n/                Fluent loading shared by UI, CLI, MCP
    wm-store/               SQLite, migrations, job queue
    wm-ingest/              parsers, chunker, watcher, bookmarks
    wm-models/              catalog.toml, hardware, estimate, downloader, Engine trait
    wm-engine-llama/        llama.cpp engine (generate, embed, rerank)
    wm-engine-http/         LM Studio and Ollama adapters
    wm-retrieve/            LanceDB tables, hybrid search, RRF, rerank
    wm-answer/              prompt builder, streaming, citation verifier
    wm-daemon/              owns data and models, serves wm-ipc, embedded by the app
    wm-cli/                 binary `wisemann`
    wm-mcp/                 MCP server binary
    wm-eval/                evaluation runner (binary)
  packaging/macos/          bundle, entitlements, local sign and notarize script
  plugins/wisemann/         Claude Code plugin and skills
  fixtures/docs/            parser and integration fixtures
  eval/                     questions, gold passages, corpus manifest
```

## Pipelines

### Asking

```mermaid
flowchart LR
  Q["Question<br/>plus thread context and filters"] --> S["Hybrid search<br/>vector + keyword, fused, top 40"]
  S --> R["Rerank<br/>bge-reranker, keeps top 8"]
  R --> G["Generate<br/>streams the answer with [n] markers"]
  G --> V["Verify citations<br/>score each sentence against its passage;<br/>drop unsupported"]
  V --> L{"Anything left?"}
  L -- yes --> A["Cited answer<br/>plus source cards"]
  L -- no --> N["Not found<br/>calm, with a next step"]
```

With strict citations off, unsupported sentences stay but are shown without a citation chip and marked “not from your documents”.

**Retrieval.** Embed the question with bge-m3; run a vector query (top 40) and a full-text query (top 40) on the collection's LanceDB table with the user's filters; fuse with reciprocal rank fusion:

```latex
\mathrm{RRF}(p) = \sum_{r \in \{\mathrm{vec},\,\mathrm{fts}\}} \frac{1}{60 + \mathrm{rank}_r(p)}
```

Take the fused top 40, rerank with bge-reranker-v2-m3, keep the top 8 with a rerank score of at least 0.15. Fewer than 1 passage above the threshold → Not found without calling the answer model.

**Prompt** (`crates/wm-answer/prompts/answer.txt`, one per locale for the instructions only):

```
System: You answer only from the numbered passages. After every sentence that states a fact,
add the number of the passage that supports it, like [2]. If the passages don't answer the
question, reply exactly NOT_FOUND. Answer in {question_language}. Be concise.

[1] {file name} · {page or section}
{passage text}
...
[8] ...

Conversation so far (last 2 turns, summarised if over 1,000 tokens)
Question: {question}
```

**Citation verification.** Split the answer into sentences; each `[n]` must point to one of the 8 passages. Score each (sentence, passage) pair with the reranker; a pair below 0.30 is unsupported. Find the highlight span as the passage sentence with the highest token overlap with the answer sentence. Store `verified` and the span in `citation`. Thresholds live in `wm-answer/config.toml` and are tuned on the eval set.

### Indexing

1. A source is added or FSEvents reports a change; the watcher debounces for 2 s and enqueues one `index_file` job per changed file (compared by size, mtime, then SHA-256).
2. A worker pool (2 workers on 8 GB Macs, 4 otherwise) opens the file read-only through its bookmark and extracts text with locations.
3. Pages with no text layer, and image files, are recognised with Vision after the text files of the batch (**amended 9 Dec 2026**, FR-COL-08; until that ships, such files are marked `needs_ocr`). If recognition is unavailable or fails, the file is marked `needs_ocr` with a reason. Encrypted, locked or unsupported files get their error code.
4. The chunker builds passages; bge-m3 embeds them in batches of 32 on Metal.
5. Rows for the file are replaced in one LanceDB write and one SQLite transaction; the FTS index is refreshed every 500 passages and at the end of a batch.
6. `index://progress` and `index://file` events update the UI; a crash mid-job leaves the previous rows in place and the job re-runs on start.

## Data model and storage

SQLite holds everything relational; LanceDB holds passage text, vectors and the full-text index, one table per collection. The passage `id` is shared by both, so a search hit joins back to its file and location.

**Folders on disk** (`$DATA` = `~/Library/Application Support/app.craftmann.wisemann`)

```
$DATA/wisemann.db            SQLite, WAL mode
$DATA/index/<collection_id>/  LanceDB dataset (passages table)
$DATA/models/<model_id>/      GGUF files + manifest.json
$DATA/logs/                   rolling logs, 7 days, no document text
$DATA/settings.json           UI settings (theme, locale, shortcuts)
```

**SQLite schema** (migrations in `crates/store/migrations`, applied with `sqlx migrate` at start)

```sql
CREATE TABLE collection (
  id TEXT PRIMARY KEY,            -- ULID
  name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  strict_citations INTEGER NOT NULL DEFAULT 1,
  embed_model_id TEXT NOT NULL    -- vectors are only comparable within one embedding model
);
CREATE TABLE source (               -- a folder or single file the user added
  id TEXT PRIMARY KEY,
  collection_id TEXT NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  path TEXT NOT NULL,               -- absolute path, security-scoped bookmark in `bookmark`
  bookmark BLOB,
  kind TEXT NOT NULL CHECK (kind IN ('folder','file')),
  recursive INTEGER NOT NULL DEFAULT 1,
  watching INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE file (
  id TEXT PRIMARY KEY,
  source_id TEXT NOT NULL REFERENCES source(id) ON DELETE CASCADE,
  path TEXT NOT NULL UNIQUE,
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  mtime INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('queued','indexing','ok','needs_ocr','failed','unsupported')),
  error_code TEXT,                  -- e.g. PDF_ENCRYPTED, FILE_LOCKED
  pages INTEGER,
  indexed_at INTEGER
);
CREATE TABLE passage (
  id TEXT PRIMARY KEY,              -- same id as the LanceDB row
  file_id TEXT NOT NULL REFERENCES file(id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL,
  page INTEGER,                     -- PDF/PPTX page or slide
  section TEXT,                     -- heading path, sheet name, email subject
  char_start INTEGER NOT NULL,      -- offsets into the file's extracted text
  char_end INTEGER NOT NULL,
  token_count INTEGER NOT NULL,
  recognised INTEGER NOT NULL DEFAULT 0  -- 1 when the text came from OCR (FR-COL-08), shown as “recognised from a scan”
);
CREATE TABLE thread (
  id TEXT PRIMARY KEY,
  collection_id TEXT NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE message (
  id TEXT PRIMARY KEY,
  thread_id TEXT NOT NULL REFERENCES thread(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user','assistant')),
  content TEXT NOT NULL,            -- assistant: Markdown with [n] markers
  status TEXT NOT NULL CHECK (status IN ('complete','stopped','not_found','error')),
  model_id TEXT,
  latency_ms INTEGER,
  created_at INTEGER NOT NULL
);
CREATE TABLE citation (
  message_id TEXT NOT NULL REFERENCES message(id) ON DELETE CASCADE,
  n INTEGER NOT NULL,               -- the number shown in the answer
  passage_id TEXT NOT NULL,
  file_sha256 TEXT NOT NULL,        -- detects “file changed since this answer”
  span_start INTEGER NOT NULL,      -- highlighted span within the passage
  span_end INTEGER NOT NULL,
  verified INTEGER NOT NULL,
  PRIMARY KEY (message_id, n)
);
CREATE VIRTUAL TABLE message_fts USING fts5(content, content='message', content_rowid='rowid');
CREATE TABLE model (
  id TEXT PRIMARY KEY,              -- catalog id, e.g. qwen3-14b-q4_k_m
  role TEXT NOT NULL CHECK (role IN ('answer','embed','rerank')),
  engine TEXT NOT NULL CHECK (engine IN ('builtin','lmstudio','ollama')),
  path TEXT,                        -- builtin only
  size_bytes INTEGER,
  sha256 TEXT,
  measured_tps REAL,
  status TEXT NOT NULL CHECK (status IN ('downloading','ready','loaded','failed'))
);
CREATE TABLE job (                  -- durable queue for indexing and downloads
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('index_file','delete_file','download_model')),
  payload TEXT NOT NULL,            -- JSON
  state TEXT NOT NULL CHECK (state IN ('queued','running','done','failed','paused')),
  attempts INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);
```

**LanceDB `passages` table** (one per collection): `id` (string), `file_id` (string), `text` (string), `vector` (fixed-size list of f32, 1024 for bge-m3), `mime` (string), `mtime` (int64). Indexes: an FTS index on `text`; a vector index (IVF-PQ) only once a table passes 50,000 rows, brute force below that.

**Chunking.** Passages of about 350 tokens with 60-token overlap, split on headings, paragraphs, then sentences; never across a page, slide, sheet or email boundary. Tables are kept whole up to 800 tokens and rendered as Markdown rows. Each passage stores its page and heading path for the source card.

## Models

The built-in engine runs GGUF models through llama.cpp on Metal. Three roles: an answer model (chat), a search model (embeddings) and a reranker. The search model and reranker are multilingual so Vietnamese questions find English passages and the other way round.

**Catalog.** `crates/models/catalog.toml` is compiled into the app; it pins each model's Hugging Face repo, file, revision and SHA-256. Sizes below are approximate and are replaced by the real values when the catalog is filled.

| Catalog id | Role | Approx. size | Offered when budget is |
| --- | --- | --- | --- |
| `qwen3-4b-q4_k_m` | Answer, small | 2.5 GB | always (default under 12 GB) |
| `qwen3-8b-q4_k_m` | Answer, medium | 5 GB | ≥ 8 GB |
| `qwen3-14b-q4_k_m` | Answer, large | 9 GB | ≥ 12 GB |
| `qwen3-32b-q4_k_m` | Answer, extra large | 20 GB | ≥ 26 GB |
| `bge-m3-q8_0` | Search (embeddings, 1024 dims) | 0.6 GB | always |
| `bge-reranker-v2-m3-q8_0` | Rerank | 0.6 GB | always |

**Hardware detection.** Chip name from `sysctl machdep.cpu.brand_string`, memory from `hw.memsize`, GPU budget from Metal `MTLDevice.recommendedMaxWorkingSetSize` (via the `metal` crate), free disk from `statfs` on `$DATA`.

**Memory estimate.** For each model, before offering or loading it:

```latex
M = W + 2 \cdot L \cdot C \cdot H_{kv} \cdot d \cdot b + O
```

W is the GGUF file size, L the layer count, C the context length (default 16,384), H\_kv the KV heads, d the head dimension, b the bytes per KV element (2 for f16, 1 for q8\_0 KV cache), O a fixed 600 MB overhead. L, H\_kv and d come from the GGUF metadata, read without loading tensors. The search model and reranker are always counted on top.

**Recommendation rule.** Recommend the largest answer model with M ≤ 0.8 × budget; mark any model with M > 0.8 × budget “Runs slowly here” and any with M > budget “Won't fit” (not downloadable). If disk free is under the download size + 2 GB, show the disk-full error before starting.

**Download.** HTTPS from `huggingface.co` with Range requests (resume), streamed to `<file>.part`, SHA-256 computed while streaming, renamed on match, deleted on mismatch. A durable `job` row survives restart. Downloads honour the “Allow network access” setting.

**Loading.** One answer model loaded at a time; the search model and reranker stay loaded while indexing or asking and unload after 10 minutes idle. All layers offloaded to Metal (`n_gpu_layers = 999`); KV cache q8\_0 when the estimate is within 10% of budget. Measured tokens per second is stored after the first answer.

**External engines.** LM Studio (`http://localhost:1234/v1`) and Ollama (`http://localhost:11434`) through their OpenAI-compatible chat and embeddings endpoints. Only `localhost`, `127.0.0.1` or `::1` addresses are accepted in the MVP. Embeddings from an external engine create a separate index; switching the search model asks to re-index the collection, because vectors from different models can't be mixed.

## App interface contract

The Leptos UI talks to the Rust core only through Tauri commands (request, response) and events (core to UI). Each command below is an action defined once in `wm-core` and also exposed as a CLI command and an MCP tool (`04-agent-interface.md`); the Tauri layer is an adapter. All payload types live in one crate, `wm-types`, compiled for both the native core and the WASM UI, so the contract can't drift. Every command returns `Result<T, AppError>`.

### Commands

| Command | Input | Returns |
| --- | --- | --- |
| `system_info` | – | `SystemInfo { chip, memory_bytes, metal_budget_bytes, disk_free_bytes, macos_version }` |
| `settings_get` / `settings_set` | – / `Settings` | `Settings { theme, locale, open_at_login, menu_bar, global_shortcut, network_allowed, strict_default, careful }` |
| `catalog_list` | – | `Vec<CatalogModel { id, role, size_bytes, estimate_bytes, fit: Fits\|Slow\|WontFit, recommended }>` |
| `model_list` | – | `Vec<InstalledModel>` (engine, role, status, measured\_tps) |
| `model_download` / `model_pause` / `model_remove` | `model_id` | `JobId` / `()` / `()` |
| `model_load` / `model_unload` | `model_id` | `()` |
| `engine_set` | `Engine { kind: Builtin\|LmStudio\|Ollama, base_url }` | `EngineStatus { reachable, models }` |
| `collection_list` | – | `Vec<CollectionSummary { id, name, files, passages, updated_at, status }>` |
| `collection_create` / `_rename` / `_delete` | name / id + name / id | `CollectionId` / `()` / `()` |
| `source_add` | `collection_id, paths: Vec<PathBuf>` | `Vec<SourceId>` (stores security-scoped bookmarks) |
| `source_remove` / `source_set_watching` | `source_id` / + bool | `()` |
| `collection_sources` | `collection_id` | `Vec<SourceRow { path, kind, files, watching, status }>` |
| `collection_problems` | `collection_id` | `Vec<FileProblem { path, code, fix_key }>` |
| `reindex` | `collection_id` | `JobId` |
| `ask` | `AskRequest { collection_id, thread_id?, question, filters, strict }` | `AskHandle { thread_id, message_id }` (answer arrives as events) |
| `ask_cancel` | `message_id` | `()` |
| `compare` | `message_id, passage_ids` | `Comparison { summary, columns, aspects }` |
| `thread_list` / `thread_search` / `thread_get` | paging / query / id | `Vec<ThreadSummary>` / `Vec<ThreadSummary>` / `Thread` |
| `open_source` | `passage_id` | `()` (opens the file; PDFs at the page) |
| `export_answer` | `message_id, path` | `()` (Markdown with footnotes) |
| `wipe_all` | confirm token | `()` |

### Events

| Event | Payload | Rate |
| --- | --- | --- |
| `ask://token` | `{ message_id, text }` | batched every 30 ms |
| `ask://sources` | `{ message_id, passages: Vec<PassageCard> }` | once, before the first token |
| `ask://done` | `{ message_id, status, citations: Vec<Citation>, removed_sentences }` | once |
| `index://progress` | `{ collection_id, done, total, current_file, current_page }` | at most 4 per second |
| `index://file` | `{ file_id, status, error_code? }` | per file |
| `model://progress` | `{ model_id, bytes, total, eta_s }` | at most 4 per second |
| `engine://status` | `EngineStatus` | on change |
| `system://memory` | `{ used_bytes, budget_bytes }` | every 5 s while Models is open |

### Errors

`AppError { code, detail }`; the UI maps `code` to Fluent strings, never shows `detail` except in the log view. Codes: `MODEL_MISSING`, `MODEL_OOM`, `MODEL_CHECKSUM`, `ENGINE_UNREACHABLE`, `DISK_FULL`, `NETWORK_DISABLED`, `FILE_LOCKED`, `PDF_ENCRYPTED`, `UNSUPPORTED_TYPE`, `NO_TEXT_LAYER`, `PERMISSION_DENIED`, `INDEX_CORRUPT`, `CANCELLED`, `INTERNAL`.

### UI routes and state

| Route | Screen (canvas) |
| --- | --- |
| `/welcome`, `/setup/models`, `/setup/collection` | Welcome, Pick models, First collection |
| `/c/:id` | Ask (states: answer, streaming, not found, empty, no model, error) |
| `/c/:id/compare/:message` | Compare |
| `/c/:id/manage` | Collection (indexing, errors, delete dialog) |
| `/history`, `/models`, `/settings/:tab` | History, Models, Settings |

Global state in a Leptos `Store`: settings, current collection, collection list, engine status, active downloads, active indexing. Screen state stays local. The `state` tweak on each canvas screen maps one-to-one to a UI state the component must render.

## Security, privacy and macOS packaging

The app ships outside the Mac App Store as a notarized DMG on GitHub Releases. **Amended 1 Dec 2026 (owner decision): it is not sandboxed.** It is a regular Developer ID app with the Hardened Runtime, so it can read any folder or file the user adds (macOS still asks for Documents, Desktop and Downloads), the CLI can add paths itself, and there are no security-scoped bookmarks to maintain. A Mac App Store build is out of scope for v1; if it returns, the sandbox and bookmarks come back with it.

**Bundle.** Identifier `app.craftmann.wisemann`; target `aarch64-apple-darwin` only; `minimumSystemVersion` 14.0; Hardened Runtime on. `$DATA` is `~/Library/Application Support/app.craftmann.wisemann`.

**Entitlements** (`packaging/macos/entitlements.plist`): none. The Hardened Runtime needs no exception: Metal inference works without JIT or unsigned-memory entitlements. Not requested: camera, microphone, contacts, full disk access, and no App Sandbox. The network allow-list is enforced in code by the `net` module, not by an entitlement.

**Privacy rules in code**

- Documents are only read, never written or moved; the core opens files read-only.
- One `net` module owns every outbound request and enforces an allow-list: `huggingface.co`, `cdn-lfs.huggingface.co` and its redirect hosts for downloads, and loopback for engines. Any other host fails with `NETWORK_DISABLED`.
- Logs never contain document text, questions or answers; they hold ids, timings and error codes.
- “Delete all indexes and history” removes `wisemann.db` and `index/`, keeps `models/`.
- The webview loads only bundled assets (Tauri `csp` with `default-src 'self'`); no remote content, no CDN fonts.

**Signing and release** (GitHub Actions, `macos-14` arm64 runner)

1. CI builds and tests unsigned on every PR. Releases are signed locally by the maintainer with `packaging/macos/release.sh` (Developer ID Application certificate in the login keychain); no Apple secrets live in GitHub.
2. The script notarizes with `notarytool` and staples the ticket to the `.app` and `.dmg`.
3. The maintainer publishes the DMG and its SHA-256 to a GitHub Release with `gh release`; the About screen's “Check for updates” opens the releases page.
4. Tag format `v0.1.0`; the version is read from `Cargo.toml` workspace version.

**App icon.** `cargo tauri icon design/logo/wisemann-app-icon.svg` produces `icons/icon.icns`; the menu bar icon is the small mark as a template image.

## Testing and quality

CI runs on every pull request on a `macos-14` arm64 runner; model-dependent tests use the smallest catalog model, cached between runs.

| Layer | What | Tool | Gate |
| --- | --- | --- | --- |
| Unit | Chunker, parsers, memory estimate, recommendation rule, citation parser and verifier, RRF fusion, Fluent key parity (en = vi) | `cargo nextest` | Every PR |
| Parser fixtures | `fixtures/docs/`: 30 files covering every type plus encrypted PDF, scanned PDF, locked file, unsupported `.pages`, Vietnamese DOCX | `insta` snapshot of extracted text and locations | Every PR |
| Integration | Index the fixture corpus, ask 20 questions, check citations resolve and spans exist; watcher re-indexes one edited file; delete leaves sources untouched | `cargo nextest --features it` with Qwen3 4B | Every PR |
| Network | Run the integration suite with a socket recorder; fail on any non-allow-listed host | custom `net` test hook | Every PR |
| UI | Each route renders every canvas state in light/dark and en/vi without missing keys; keyboard flow for onboarding and ask | `wasm-bindgen-test` + Tauri WebDriver (`tauri-driver`) | Nightly |
| Answer quality | `eval/` set: 150 questions over a public contract and policy corpus (100 answerable with gold passages, 50 unanswerable; 30 in Vietnamese). Reports citation precision, not-found correctness, answer recall | `cargo run -p wm-eval` | Nightly, and before each release; must meet NFR-QUAL-01/02 |
| Performance | Cold start, time to first token, retrieval at 100k passages, indexing pages/s, idle memory | `criterion` + scripted app run | Weekly and before release; must meet NFR-PERF |
| Supply chain | Licences, advisories, duplicate deps; no analytics crates | `cargo deny`, `cargo audit` | Every PR |

**Release checklist** (in `RELEASE.md`)

- [ ] Eval and performance reports attached to the release PR and within targets
- [ ] Manual pass on the floor machine (M1, 8 GB): onboarding to first cited answer in under 10 minutes
- [ ] Every canvas screen and state checked against the build in light, dark, English and Vietnamese
- [ ] VoiceOver pass on onboarding, ask and settings
- [ ] Signed, notarized, stapled; `spctl -a -vv` passes on a clean Mac
- [ ] Changelog and licences screen updated

## Build plan for Claude Code

Every task adds its action, CLI command, MCP tool and UI together (FR-AGT-01). Work in this order; each milestone ends with its done criteria passing in CI. One pull request per numbered task, titled with its FR or NFR ids. Claude Code reads `CLAUDE.md`, `design/DESIGN.md` and this spec before each milestone.

1. **M0 Skeleton.** Cargo workspace and crates as in Architecture; Tauri 2 shell with a Leptos 0.8 CSR frontend built by Trunk; `design/` CSS, fonts and icons wired in; sandbox entitlements; CI with `cargo deny`, `nextest`, unsigned build; `wm-core` registry with the parity test, `wm-ipc`, `wm-daemon` skeleton, `wm-cli` and `wm-mcp` answering `system_info` (see `04-agent-interface.md`); spikes: sandboxed pdfium and llama.cpp Metal, CLI reaching the app's socket, PDF opening at a page.
   - Done: the app opens a window showing the sidebar from the canvas in light and dark; `wisemann status` and the MCP `system_info` tool work through the real socket; parity test and CI green.
2. **M1 Store and types.** `wm-types` shared types; SQLite migrations; settings persistence; Fluent loading for en and vi with a key-parity test; theme and locale switching.
   - Done: FR-SET-01, FR-SET-02, NFR-I18N-01 tests pass.
3. **M2 Ingestion.** Parsers per type, chunker, security-scoped bookmarks, FSEvents watcher with debounce, durable job queue, per-file status and error codes.
   - Done: fixture corpus indexes with correct locations; FR-COL-02 to FR-COL-06 pass (embeddings stubbed).
4. **M3 Models.** Hardware detection, catalog, memory estimate, downloader with resume and checksum, llama.cpp engine (load, embed, rerank, generate, cancel), LM Studio and Ollama adapters.
   - Done: FR-ONB-03 to FR-ONB-05, FR-MOD-01 to FR-MOD-04 pass; embeddings now real.
5. **M4 Retrieval and answers.** LanceDB tables and FTS index, hybrid search with RRF, reranker, prompt builder, streaming, citation parser and verifier, strict mode, not found, follow-ups, filters.
   - Done: FR-ASK-01 to FR-ASK-10 pass; eval meets NFR-QUAL-01/02 on Qwen3 14B.
6. **M5 Screens.** Every canvas screen and state as Leptos components using `wm-*` classes only: onboarding, ask, compare, collection, history, models, settings, menu bar mini window.
   - Done: UI test renders all states in both themes and languages; FR-CMP, FR-HIS, FR-SET-03 to FR-SET-06 pass.
7. **M6 Hardening.** Performance work to NFR-PERF targets, crash-safe indexing, network allow-list test, VoiceOver labels, export to Markdown.
   - Done: performance and network suites pass; NFR-A11Y-01 manual pass.
8. **M7 Release.** Signing, notarization, DMG, release workflow, release checklist.
   - Done: v0.1.0 tagged and published with eval and performance reports.

## Decisions and open questions

| Decision | Chosen | Why | Alternative kept open |
| --- | --- | --- | --- |
| UI framework | Leptos 0.8 (CSR) inside Tauri 2 | Pure Rust as agreed; Tauri gives native menus, tray, dialogs, signing and bundling | Dioxus desktop; the `wm-*` CSS contract works for both |
| Keyword search | LanceDB's built-in full-text index, not a separate Tantivy index | One store, one transaction, hybrid search built in; fewer moving parts | Tantivy if FTS quality on Vietnamese falls short in eval |
| Search model | bge-m3 (multilingual), not nomic-embed-text | Vietnamese questions over English documents and the reverse | multilingual-e5 if bge-m3 is too slow on 8 GB Macs |
| Answer models | Qwen3 family in GGUF Q4\_K\_M | Strong instruction following and Vietnamese, sizes from 4B to 32B | Gemma 3 as a second family in the catalog |
| Inference | llama.cpp through `llama-cpp-2` with Metal | Mature Metal backend, embeddings and reranking in one engine | MLX later, behind the same `Engine` trait |
| Agent interface | One action layer (`wm-core`); CLI and MCP are clients of the daemon over a local socket; agent access off by default | AI-native from M0; no UI-only features (`04-agent-interface.md`) | OpenAI-compatible HTTP API in v1 |
| Distribution | Notarized DMG on GitHub Releases, not sandboxed | Free, no App Store review cycle; unsandboxed so folders stay readable across launches without bookmarks (owner decision, 1 Dec 2026) | Mac App Store after v1 |

**Open questions for you**

- [ ] Apple Developer account: is the CraftMann team account ready for Developer ID signing and notarization?
- [ ] Minimum macOS: 14 Sonoma keeps the Metal and sandbox APIs simple. Is dropping macOS 13 acceptable?
- [ ] Evaluation corpus: which public contracts and policies (English and Vietnamese) can we use and publish in the repo?
- [ ] Menu bar quick-ask window (FR-SET-03) has no canvas screen yet; design it now or ship without it?
- [ ] Brand: the app is now WiseMann (owl logo, sunny and teal palette, wm- prefixes). Confirm the bundle id app.craftmann.wisemann before the first signed build.

## Sources

- [Tauri 2.12.6 release notes](https://v2.tauri.app/de/release/tauri/v2.12.6/) (latest 2.x at the time of writing)
- [Leptos releases](https://github.com/leptos-rs/leptos/releases) and [leptos on docs.rs](https://docs.rs/crate/leptos/latest) (0.8 stable, 0.9 in beta)
- [llama-cpp-2 crate](https://docs.rs/crate/llama-cpp-2/0.1.150/source/Cargo.toml.orig) (Metal enabled by default on Apple Silicon)
- [LanceDB Rust crate](https://docs.rs/lancedb/=0.40.0/) and [LanceDB search docs](https://docs.lancedb.com/search) (vector, full-text and hybrid search)
- [CraftMann](https://www.craftmann.app/) (studio principles and licence)
- WiseMann — App Designs and WiseMann design system
