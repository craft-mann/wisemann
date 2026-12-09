# UI task audit (0.2.3, B1)

Every `spawn_local` call in `apps/ui/src`, read line by line on 9 Dec 2026. The plan said 76 sites; that count included the 12 `use` lines. There are **64 call sites in 13 files**.

The rule: a task that ends after its screen is gone must not touch that screen's signals, `NodeRef`s or `StoredValue`s (using a disposed one panics in the WebAssembly). Tools: `core::Alive` (false once the screen is removed), `core::Latest` (`Alive` plus "newest request wins", new in 0.2.3), `try_*` accessors. A `StoredValue` holding an `Alive` is read with `try_get_value` when the caller can run after an `await`.

Verdicts: **safe** (captures nothing disposable, or only app-level signals), **guarded** (already checked in 0.2.2), **fixed** (unsafe, fixed in 0.2.3).

| File | Sites | Verdict |
| --- | --- | --- |
| `main.rs` (84, 185, 197, 223, 242, 311, 369) | 7 | safe. Signals belong to `App`, which lives as long as the window. `Store::change` captures only the app's settings signal. |
| `confirm.rs` (28, 55) | 2 | safe. `ConfirmHost` is mounted once at the top of the app. |
| `core.rs` (119, 175) | 2 | safe. They register a listener and keep the closure; the handlers passed in are checked by their callers (below). |
| `quick.rs` (87, 109, 184, 203, 226, 252, 275, 301) | 8 | safe. The quick-ask window builds `Quick` once and never removes it. If it ever becomes conditional, add `Alive`. The listener at 152 is guarded by its alive flag. |
| `thinking.rs` (108, 191, 200) | 3 | guarded (`try_get_untracked`/`try_set`, alive flag). |
| `collection.rs` (71, 172, 198, 212, 231, 485, 512, 567) | 8 | guarded. `collections` is the app's signal; the rest check `Alive` or `try_get_value`. |
| `ask.rs` 99, 579, 702, 715 | 4 | safe (own owned values only). |
| `ask.rs` 480 (the answer task) | 1 | guarded (`gone()` after every await). |
| `ask.rs` 255, 270 (copy, save) | 2 | **fixed**: `copied`/`saved` set after the clipboard or save dialog; the answer card is rebuilt when answers change. `Alive` added. |
| `ask.rs` 366, 380, 439 (`careful`, `load_thread`, `reload_threads`) | 3 | **fixed**: wrote screen signals after an await. Checked against the screen's `Alive`. |
| `history.rs` 114 | 1 | **fixed**: `threads.set` after an await, and an older search could overwrite a newer one. Now `Latest`. |
| `compare.rs` 132, 141, 151 | 3 | **fixed**: `result.set` and `copied.set` after an await. `Alive`. |
| `models.rs` 174, 189 (refresh, system info) | 2 | **fixed**: the poll's request in flight when the screen closed. `Alive`. |
| `models.rs` 209 (`act`) | 1 | safe: its only write is `refresh`, which is guarded (`try_get_value`, found by the fuzz). |
| `onboarding.rs` 89, 117, 195, 334 | 4 | **fixed**: refresh, system info, `busy`, folder pick. `on_done` and `collections` belong to the app and still run. |
| `onboarding.rs` 162 | 1 | safe (downloads, writes nothing). |
| `settings.rs` 77, 101, 251 | 3 | **fixed**: copy button, agent poll, agent status. |
| `settings.rs` 125 (`act`), 373, 379, 400 | 4 | safe (`act` goes through the guarded refresh; the others only call app-level commands or a root callback). |
| `viewer.rs` 150, 170 | 2 | **fixed**: the load and page tasks wrote the state with no check, so a slow load could overwrite a newer file, or land after Close. Now `Latest`: every `await` is followed by `current(n)`. |
| `viewer.rs` 201, 300 | 2 | safe (`pdf_close`, `open_path`: no signals). |

Total: 64 sites; 20 fixed (`ask` 5, `history` 1, `compare` 3, `models` 2, `onboarding` 4, `settings` 3, `viewer` 2), the other 44 safe or already guarded.

## Also found

- `viewer/viewer.js`: `open` could leave a document loaded when Close or another file came in during the load, and `draw` read the global `doc` after `close` had cleared it. Each call now keeps its own document and a stale load destroys itself.
- The two fixes of mine that the fuzz caught: reading a `StoredValue` flag after an await panics once the screen is gone (`models.rs`, `settings.rs`, `onboarding.rs` now use `try_get_value`).
- Not a panic, not changed: each visit to Ask or the quick window registers an `ask-progress` listener that is never removed (a small closure kept per visit, inert once the screen is gone). `Store::change` applies the saved settings when each request returns, so two quick changes could show the older one for a moment.

## Verification

Debug build (`trunk build`), mock core with random delays up to 300 ms, 300 steps, seeds 1 to 6: **0 errors**. The mock now returns 1 to 4 citations (text, Markdown, PDF page, missing, too large and changed files) and a real 3-page PDF, and the walk opens citations, changes page, presses Esc and closes during loads (`tests/manual/ui-fuzz.js` reports how many steps had the viewer open: 11 to 44 per seed, PDF pages drawn in 0 to 8). Reproduced in a browser, not in the desktop app.

## After OCR (A2)

The mock now cites a scanned PDF page and a photo marked `recognised`; the label showed in 14 to 67 steps per seed. Debug build, lag 300 ms, 300 steps, seeds 1 to 6: **0 errors**. Browser only, not the desktop app.
