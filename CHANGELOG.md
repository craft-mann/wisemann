# Changelog

## 0.1.0 (2 Dec 2026)

First release. A free, offline macOS (Apple Silicon, 14+) assistant that answers from your own documents, with every answer cited.

- Collections of folders and files (picker or drag and drop), watched for changes; PDF, DOCX, XLSX, PPTX, Markdown, TXT, HTML, EML.
- Hybrid search with reranking, streaming cited answers, "not found" when nothing supports an answer, follow-ups, filters by file type and date, English and Vietnamese.
- Source cards with the cited span, open at the passage (opens the file; macOS Preview cannot jump to a page), copy or export an answer as Markdown.
- Compare: cited passages side by side, with amendments marked.
- History, quick-ask window (Option+Space), menu-bar icon, open at login.
- Models: built-in engine (llama.cpp on Metal) with download and verification, plus LM Studio and Ollama.
- `wisemann` command line and an MCP server, off until you switch agent access on; each app needs approval.
- No telemetry. The only network use is model downloads from an allow-list and the backends you configure.
- Known limits: citation precision 89.7% (target 95%); questions with a false premise are often answered instead of refused; the bundle is 295 MB.
