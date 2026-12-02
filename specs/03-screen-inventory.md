# WiseMann — Screen inventory for Claude Code

Version 0.1 · 30 Nov 2026

Each screen on the canvas is one file with three tweaks: `theme` (light, dark), `locale` (en, vi) and, where listed, `state` or `tab`. Build one Leptos component per screen that renders every state below; the Dark theme and Tiếng Việt pages are the same files with different tweaks.

## Screens

| Screen file | Route | States to implement | Requirements |
| --- | --- | --- | --- |
| `Welcome.dc.html` | `/welcome` | single state | FR-ONB-01, FR-ONB-02 |
| `Onboarding.dc.html` | `/setup/models` | single state | FR-ONB-03 to FR-ONB-05 |
| `SetupCollection.dc.html` | `/setup/collection` | single state | FR-ONB-06, FR-ONB-07, FR-COL-02 |
| `Main.dc.html` | `/c/:id` | answer (default), streaming, notfound, empty, nomodel, error | FR-ASK-01 to FR-ASK-11 |
| `Compare.dc.html` | `/c/:id/compare/:message` | single state | FR-CMP-01, FR-CMP-02 |
| `Collections.dc.html` | `/c/:id/manage` | indexing (default), errors, delete | FR-COL-01 to FR-COL-07 |
| `History.dc.html` | `/history` | single state | FR-HIS-01 to FR-HIS-03 |
| `Models.dc.html` | `/models` | ok (default), unreachable | FR-MOD-01 to FR-MOD-04 |
| `Settings.dc.html` | `/settings/:tab` | tab: general (default), privacy, shortcuts, about | FR-SET-01 to FR-SET-06 |
| `EmptyApp.dc.html` | `/ (no collections)` | single state | FR-COL-02 |

## All artboards by canvas page

| Page | Artboard | Title |
| --- | --- | --- |
| App flow | `Welcome.dc.html` | 1 · Welcome |
| App flow | `Onboarding.dc.html` | 2 · Choose an AI model |
| App flow | `SetupCollection.dc.html` | 3 · First collection |
| App flow | `Main.dc.html` | 4 · Ask: cited answer |
| App flow | `Compare.dc.html` | 5 · Compare clauses |
| App flow | `Collections.dc.html` | 6 · Collection |
| App flow | `History.dc.html` | 7 · History |
| App flow | `Models.dc.html` | 8 · AI models |
| App flow | `Settings.dc.html` | 9 · Settings: general |
| App flow | `Settings-privacy.dc.html` | 10 · Settings: privacy |
| App flow | `Settings-shortcuts.dc.html` | 11 · Settings: shortcuts |
| App flow | `Settings-about.dc.html` | 12 · Settings: about |
| States | `State-ask-empty.dc.html` | Ask: new collection, no questions |
| States | `State-ask-streaming.dc.html` | Ask: answer streaming |
| States | `State-ask-notfound.dc.html` | Ask: not found in documents |
| States | `State-ask-nomodel.dc.html` | Ask: no model loaded |
| States | `State-ask-error.dc.html` | Ask: out of memory |
| States | `State-collection-errors.dc.html` | Collection: files couldn't be read |
| States | `State-collection-delete.dc.html` | Collection: delete dialog |
| States | `State-models-unreachable.dc.html` | Models: engine unreachable |
| States | `EmptyApp.dc.html` | No collections yet |
| Dark theme | `Dark-Welcome.dc.html` | Dark · 1 · Welcome |
| Dark theme | `Dark-Onboarding.dc.html` | Dark · 2 · Choose an AI model |
| Dark theme | `Dark-SetupCollection.dc.html` | Dark · 3 · First collection |
| Dark theme | `Dark-Main.dc.html` | Dark · 4 · Ask: cited answer |
| Dark theme | `Dark-Compare.dc.html` | Dark · 5 · Compare clauses |
| Dark theme | `Dark-Collections.dc.html` | Dark · 6 · Collection |
| Dark theme | `Dark-History.dc.html` | Dark · 7 · History |
| Dark theme | `Dark-Models.dc.html` | Dark · 8 · AI models |
| Dark theme | `Dark-Settings.dc.html` | Dark · 9 · Settings: general |
| Dark theme | `Dark-Settings-privacy.dc.html` | Dark · Settings: privacy |
| Dark theme | `Dark-State-ask-notfound.dc.html` | Dark · Ask: not found |
| Dark theme | `Dark-State-ask-streaming.dc.html` | Dark · Ask: streaming |
| Dark theme | `Dark-State-collection-delete.dc.html` | Dark · Collection: delete dialog |
| Tiếng Việt | `VI-Welcome.dc.html` | Tiếng Việt · 1 · Welcome |
| Tiếng Việt | `VI-Onboarding.dc.html` | Tiếng Việt · 2 · Choose an AI model |
| Tiếng Việt | `VI-SetupCollection.dc.html` | Tiếng Việt · 3 · First collection |
| Tiếng Việt | `VI-Main.dc.html` | Tiếng Việt · 4 · Ask: cited answer |
| Tiếng Việt | `VI-Compare.dc.html` | Tiếng Việt · 5 · Compare clauses |
| Tiếng Việt | `VI-Collections.dc.html` | Tiếng Việt · 6 · Collection |
| Tiếng Việt | `VI-History.dc.html` | Tiếng Việt · 7 · History |
| Tiếng Việt | `VI-Models.dc.html` | Tiếng Việt · 8 · AI models |
| Tiếng Việt | `VI-Settings.dc.html` | Tiếng Việt · 9 · Settings: general |
| Tiếng Việt | `VI-EmptyApp.dc.html` | Tiếng Việt · No collections yet |
| Tiếng Việt | `VI-State-ask-notfound.dc.html` | Tiếng Việt · Không tìm thấy |
| Tiếng Việt | `VI-State-collection-errors.dc.html` | Tiếng Việt · Lỗi đọc tệp |
| Tiếng Việt | `VI-Settings-privacy.dc.html` | Tiếng Việt · Cài đặt: quyền riêng tư |

## Added for the MVP (quick ask and agents)

| Screen file | Route | States | Requirements |
| --- | --- | --- | --- |
| `QuickAsk.dc.html` (+ Dark-, VI-) | menu-bar window, 420 × 520 | empty, streaming, answer, notfound, nomodel, error (`State-quickask-*`) | FR-SET-03 |
| `Settings-agents.dc.html` (+ Dark-, VI-) | `/settings/agents` | single state (master switch, connection, approved apps, permissions, activity) | FR-AGT-04 to FR-AGT-06, FR-AGT-08, FR-AGT-12 |
| `State-agent-confirm.dc.html` | dialog over any screen | confirm an action | FR-AGT-07 |
| `State-agent-confirm-read.dc.html` | dialog over any screen | approve reading passages (privacy note) | FR-AGT-06, FR-AGT-09 |

## Not yet designed

- Nothing else. Build the menu bar quick-ask window and the agent screens from the canvas once the artboards above exist.
