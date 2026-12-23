# Release plan: 0.2.4

**Written after the fact, 23 Dec 2026.** No plan was written before 0.2.4; this file rebuilds it from the git history (`v0.2.3..v0.2.4`, 10 to 15 Dec 2026), `docs/release-notes/0.2.4.md`, `CHANGELOG.md` and `RELEASE.md`, so every release has a plan on file. Where the original intent is not recorded, it says so.

0.2.4 came from testing real scanned Vietnamese documents with 0.2.3. That found three faults in how citations are shown (a highlight that covered a page, two citations both numbered `[1]`, an answer out of sight below the input). Two planned items were added: more file types, and the opt-in update check promised for 0.3 (`release-plan-0.2-0.3.md`, item 7, confirmed by the owner on 2 Dec 2026).

## Rules for this release

- Same as 0.2.1 to 0.2.3: no eval answers in prompts, no language-specific rule without the owner's approval, real documents are third-party data (throwaway copies, counts only), nothing pushed or released by me.
- Spec: amended on 15 Dec 2026 (`02`: FR-COL-03 types, new FR-SET-08, NFR-PRIV-01 allows the one update request when the switch is on). The owner approved the update check on 2 Dec 2026; the file types were added in the same amendment.
- Parity: the update check has the action `update_status` (Free tier), the CLI `wisemann update` and the MCP tool, and a Settings switch. Strings in English and Vietnamese.

## Scope and result

| # | Item | Spec | Commits | Result |
| --- | --- | --- | --- | --- |
| 1 | Highlight stops at list bullets, prefers the shorter match; stamp junk (Latin mixed with Cyrillic or Thai) dropped from OCR text | FR-ASK-03, FR-COL-08 | 53f5395 | Shipped |
| 2 | A highlight inside a very long sentence is narrowed to the 30 best-matching words | FR-ASK-03 | bd68544 | Shipped |
| 3 | One number per cited place (passage and span), in order of appearance; each number opens its own card and highlight | FR-ASK-03 | 50f10da | Shipped. History keeps old numbers |
| 4 | Newest question scrolls into view when asked and when answered | FR-ASK | 781dd4b | Shipped. Checked in a browser with the mock core, not in the desktop app |
| 5 | Read RTF, ODT, CSV (and TSV) and EPUB | FR-COL-03 | 104255e | Shipped. Fixtures `memo.rtf`, `minutes.odt`, `staff.csv`, `guide.epub` |
| 6 | Opt-in update check, off by default; network allow-list names the one address; `update_status`, `wisemann update` | FR-SET-08, NFR-PRIV-01 | fa7ee14 | Shipped |
| 7 | The update check says why it failed (status error, Settings line, CLI) | FR-SET-08 | 1daad63 | Shipped |
| 8 | Version, release notes, changelog heading, dev eval, `RELEASE.md` status, DMG SHA-256 in the notes | | 5b6f890, 3f04f95, 5a3e310, bb95176 | Shipped |

## Measurement

- Dev split run once after item 3 (`eval-results.md`, "0.2.4"): identical to 0.2.2 (answered 92.2%, precision 95.1%, false premises refused 90.9%, off-topic 100%). Median latency 13.0 s against 8.6 s, not repeated, not explained.
- Held split **not re-run**: the only answer-path change is how citations are numbered and highlighted, and the eval counts per cited passage. The 0.2.3 held result stands (precision 91%, answered 84%, false premises 75%, off-topic 100%).
- Signed, notarized and stapled 15 Dec 2026; `make check` and `make deny` pass; DMG SHA-256 `d4dbb9c8…`.

## Not done, carried forward

- The update notice has not yet seen a real newer release (it could not before 0.2.5 or later exists).
- 8 GB Mac, macOS 14, real scans as an error rate, VoiceOver pass, frame time (NFR-PERF-07): unchanged from 0.2.3.
- Quality targets still unmet: precision 91% (95%), false premises 75% (90%) on held.
- The latency rise on the dev run.

## After 0.2.4 (feeds `release-plan-0.2.5.md`)

- 5f6bfed: the update check asks again after an upgrade and names the running version (found when 0.2.4 still said "0.2.3 is the newest").
- eb6f0b3: `bundle.sh` takes build copies out of LaunchServices so the installed app is not hidden.
