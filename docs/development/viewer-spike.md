# Viewer spike (0.2, item C)

Question: can a click on a citation open the file at the cited page, inside the app, with the passage highlighted?
The app's webview on macOS is WKWebView (Tauri 2). Both tests below ran in a bare WKWebView on macOS 26.6.2 (Apple
Silicon) with a generated six-page PDF (a big page number and one sentence per page). Not tested: macOS 14 (no machine
available), and the Tauri custom-protocol origin (the spike used a local http origin).

## Findings

| Test | Result |
| --- | --- |
| `<iframe src="file.pdf#page=4">` in WKWebView | **Jumps to page 4.** |
| `<embed type="application/pdf" src="file.pdf#page=4">` | Ignores the fragment, shows page 1. Do not use. |
| `#page=4&search=refund%20window` (system view) | Jumps to page 4, **no highlight**. The system view ignores `search`. |
| PDF.js 5.4.149 (`pdf.min.mjs` + worker), render page 4 to a canvas, find the quote in the text content, draw a highlight | **Works**, offline, no network. The spike placed the highlight from per-character widths (approximate); a build uses the text layer's ranges. |

## Decision

The system view gives the page but not the highlight, and the criterion is "opens at the cited page with the passage
highlighted". So **PDF.js is the viewer for PDFs**. Cost:

- Ships `pdf.min.mjs` (0.39 MB) and `pdf.worker.min.mjs` (1.04 MB): about 1.4 MB. Standard fonts (0.8 MB) and CMaps
  (1.6 MB, for CJK) are optional; Vietnamese is Latin script and does not need CMaps. Apache-2.0, compatible with
  `cargo deny` policy (it is not a crate; add it to `NOTICE` and `THIRD_PARTY_LICENSES.md`).
- Passages carry `page` already (`Citation.page`, and the chunker never crosses a page), so no index change.
- CSP: keep `default-src 'self'`; add `worker-src 'self'`. Feed the file to PDF.js as bytes from a core command
  (`getDocument({ data })`), so no `asset:` or `file:` access is opened in the webview.
- PDF.js must make no requests: pass `isEvalSupported: false`, `enableScripting: false`, no external fonts or CMap URLs.
  Add a test that the viewer page makes no network request (as the network guard test does for the core).

## Open (to verify while building, not blockers)

- PDF.js 5.x targets recent WebKit. macOS 14 ships an older WKWebView. If it fails there, use the package's `legacy/`
  build (larger). We cannot check macOS 14 here; ask a tester, or keep the legacy build as the default.
- Highlight by text-layer ranges across several text items (a passage often spans lines), and scrolling it into view.
- Scanned PDFs have no text layer: show the page, no highlight, until OCR (0.3).

## Proposed shape for the other file types (to confirm)

Not PDF: show the parsed text of the file in the same viewer frame, scrolled to the cited passage and highlighted,
labelled with the location the index already knows (slide, sheet, section). Images and scans: show the image. This
keeps one viewer, one action (`document_view`: file, passage id; CLI and MCP return the location and text, never
open a window for an agent), and no new parsers.
