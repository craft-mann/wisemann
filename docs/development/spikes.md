# Feasibility spikes

A spike passes only when run on the real target (macOS 14+, Apple Silicon, sandbox entitlements on). Record date, machine, signing and result.

| ID | Question | Status | Result |
| --- | --- | --- | --- |
| S1 | Can a sandboxed WiseMann serve a Unix socket that an unsandboxed terminal CLI and the MCP server can reach? | **Pass** (30 Nov 2026, MacBook M4 Pro, macOS 26.6.2, ad-hoc signed with `packaging/macos/entitlements.plist`) | Bind and connect both work. The full container data path exceeds the 104-byte `sun_path` limit (`path must be shorter than SUN_LEN`), so the sandboxed app binds `~/Library/Containers/app.craftmann.wisemann/Data/tmp/wm.sock` (`$HOME/tmp/wm.sock` inside the sandbox). `wisemann status` and `wisemann system info` from the bundle's `Contents/MacOS` reached it. Re-check with the Developer ID signature and hardened runtime in M7. |
| S2 | Does bundled `libpdfium` (arm64) load and extract text inside the sandbox? | Open. M2 uses pure-Rust `lopdf` so indexing works without a native library; pdfium is still wanted for layout and page rendering, so run this before M5 | |
| S3 | Does `llama-cpp-2` with Metal load a model and run inference inside the sandbox, with `n_gpu_layers = 999`? | Open: run when `wm-engine-llama` lands (M3) | Needs `cmake` and a small GGUF. |
| S4 | Can "Open at this passage" (FR-ASK-06) open a PDF at a page from a sandboxed app? | Open, expected hard | Preview has no page argument for `open`; its AppleScript dictionary has no page navigation. Likely fallback: open the file and show the page number in a toast. Decide with the maintainer before M5. |
