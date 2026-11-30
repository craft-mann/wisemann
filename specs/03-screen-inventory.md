# WiseMann — Screen inventory for Claude Code

Version 0.1 · 30 Nov 2026 · Design canvas: https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7

Each screen on the canvas is one file with three tweaks: `theme` (light, dark), `locale` (en, vi) and, where listed, `state` or `tab`. Build one Leptos component per screen that renders every state below; the Dark theme and Tiếng Việt pages are the same files with different tweaks.

## Screens

| Screen file | Route | States to implement | Requirements |
| --- | --- | --- | --- |
| [Welcome.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Welcome) | `/welcome` | single state | FR-ONB-01, FR-ONB-02 |
| [Onboarding.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Onboarding) | `/setup/models` | single state | FR-ONB-03 to FR-ONB-05 |
| [SetupCollection.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-SetupCollection) | `/setup/collection` | single state | FR-ONB-06, FR-ONB-07, FR-COL-02 |
| [Main.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Main) | `/c/:id` | answer (default), streaming, notfound, empty, nomodel, error | FR-ASK-01 to FR-ASK-11 |
| [Compare.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Compare) | `/c/:id/compare/:message` | single state | FR-CMP-01, FR-CMP-02 |
| [Collections.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Collections) | `/c/:id/manage` | indexing (default), errors, delete | FR-COL-01 to FR-COL-07 |
| [History.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-History) | `/history` | single state | FR-HIS-01 to FR-HIS-03 |
| [Models.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Models) | `/models` | ok (default), unreachable | FR-MOD-01 to FR-MOD-04 |
| [Settings.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Settings) | `/settings/:tab` | tab: general (default), privacy, shortcuts, about | FR-SET-01 to FR-SET-06 |
| [EmptyApp.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-EmptyApp) | `/ (no collections)` | single state | FR-COL-02 |

## All artboards by canvas page

| Page | Artboard | Title |
| --- | --- | --- |
| App flow | [Welcome.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Welcome) | 1 · Welcome |
| App flow | [Onboarding.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Onboarding) | 2 · Choose an AI model |
| App flow | [SetupCollection.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-SetupCollection) | 3 · First collection |
| App flow | [Main.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Main) | 4 · Ask: cited answer |
| App flow | [Compare.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Compare) | 5 · Compare clauses |
| App flow | [Collections.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Collections) | 6 · Collection |
| App flow | [History.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-History) | 7 · History |
| App flow | [Models.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Models) | 8 · AI models |
| App flow | [Settings.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Settings) | 9 · Settings: general |
| App flow | [Settings-privacy.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Settings-privacy) | 10 · Settings: privacy |
| App flow | [Settings-shortcuts.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Settings-shortcuts) | 11 · Settings: shortcuts |
| App flow | [Settings-about.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Settings-about) | 12 · Settings: about |
| States | [State-ask-empty.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-ask-empty) | Ask: new collection, no questions |
| States | [State-ask-streaming.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-ask-streaming) | Ask: answer streaming |
| States | [State-ask-notfound.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-ask-notfound) | Ask: not found in documents |
| States | [State-ask-nomodel.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-ask-nomodel) | Ask: no model loaded |
| States | [State-ask-error.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-ask-error) | Ask: out of memory |
| States | [State-collection-errors.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-collection-errors) | Collection: files couldn't be read |
| States | [State-collection-delete.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-collection-delete) | Collection: delete dialog |
| States | [State-models-unreachable.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-models-unreachable) | Models: engine unreachable |
| States | [EmptyApp.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-EmptyApp) | No collections yet |
| Dark theme | [Dark-Welcome.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-Welcome) | Dark · 1 · Welcome |
| Dark theme | [Dark-Onboarding.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-Onboarding) | Dark · 2 · Choose an AI model |
| Dark theme | [Dark-SetupCollection.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-SetupCollection) | Dark · 3 · First collection |
| Dark theme | [Dark-Main.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-Main) | Dark · 4 · Ask: cited answer |
| Dark theme | [Dark-Compare.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-Compare) | Dark · 5 · Compare clauses |
| Dark theme | [Dark-Collections.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-Collections) | Dark · 6 · Collection |
| Dark theme | [Dark-History.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-History) | Dark · 7 · History |
| Dark theme | [Dark-Models.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-Models) | Dark · 8 · AI models |
| Dark theme | [Dark-Settings.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-Settings) | Dark · 9 · Settings: general |
| Dark theme | [Dark-Settings-privacy.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-Settings-privacy) | Dark · Settings: privacy |
| Dark theme | [Dark-State-ask-notfound.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-State-ask-notfound) | Dark · Ask: not found |
| Dark theme | [Dark-State-ask-streaming.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-State-ask-streaming) | Dark · Ask: streaming |
| Dark theme | [Dark-State-collection-delete.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Dark-State-collection-delete) | Dark · Collection: delete dialog |
| Tiếng Việt | [VI-Welcome.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-Welcome) | Tiếng Việt · 1 · Welcome |
| Tiếng Việt | [VI-Onboarding.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-Onboarding) | Tiếng Việt · 2 · Choose an AI model |
| Tiếng Việt | [VI-SetupCollection.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-SetupCollection) | Tiếng Việt · 3 · First collection |
| Tiếng Việt | [VI-Main.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-Main) | Tiếng Việt · 4 · Ask: cited answer |
| Tiếng Việt | [VI-Compare.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-Compare) | Tiếng Việt · 5 · Compare clauses |
| Tiếng Việt | [VI-Collections.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-Collections) | Tiếng Việt · 6 · Collection |
| Tiếng Việt | [VI-History.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-History) | Tiếng Việt · 7 · History |
| Tiếng Việt | [VI-Models.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-Models) | Tiếng Việt · 8 · AI models |
| Tiếng Việt | [VI-Settings.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-Settings) | Tiếng Việt · 9 · Settings: general |
| Tiếng Việt | [VI-EmptyApp.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-EmptyApp) | Tiếng Việt · No collections yet |
| Tiếng Việt | [VI-State-ask-notfound.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-State-ask-notfound) | Tiếng Việt · Không tìm thấy |
| Tiếng Việt | [VI-State-collection-errors.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-State-collection-errors) | Tiếng Việt · Lỗi đọc tệp |
| Tiếng Việt | [VI-Settings-privacy.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-VI-Settings-privacy) | Tiếng Việt · Cài đặt: quyền riêng tư |

## Added for the MVP (quick ask and agents)

| Screen file | Route | States | Requirements |
| --- | --- | --- | --- |
| [QuickAsk.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-QuickAsk) (+ Dark-, VI-) | menu-bar window, 420 × 520 | empty, streaming, answer, notfound, nomodel, error (`State-quickask-*`) | FR-SET-03 |
| [Settings-agents.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-Settings-agents) (+ Dark-, VI-) | `/settings/agents` | single state (master switch, connection, approved apps, permissions, activity) | FR-AGT-04 to FR-AGT-06, FR-AGT-08, FR-AGT-12 |
| [State-agent-confirm.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-agent-confirm) | dialog over any screen | confirm an action | FR-AGT-07 |
| [State-agent-confirm-read.dc.html](https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7#artboard-State-agent-confirm-read) | dialog over any screen | approve reading passages (privacy note) | FR-AGT-06, FR-AGT-09 |

## Not yet designed

- Nothing else. Build the menu bar quick-ask window and the agent screens from the canvas once the artboards above exist.
