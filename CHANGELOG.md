# Changelog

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
