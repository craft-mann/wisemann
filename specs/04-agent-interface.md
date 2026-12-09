# WiseMann — Agent interface (CLI and MCP)

Version 0.1 (draft for review) · 30 Nov 2026 · Owner: Trung Tran

> **Status: proposed amendment to `02-mvp-functional-technical-spec.md`.** It moves "local API and MCP" from v1 into the MVP and adds a CLI, so WiseMann is AI-native from the first milestone. Where this file and `02` disagree, this file wins for anything about the CLI, MCP, the action layer and agent privacy; the changes to `02` and `01` are listed under "Amendments to other documents" and have been applied there.
> Reference implementation of the same idea: CaptureMann (`craft-mann/capturemann`, crates `cm-core`, `cm-ipc`, `cm-daemon`, `cm-cli`, `cm-mcp`).

## Principle

Every user-facing action exists three times with identical behaviour: a button in the app, a command in the CLI, and a tool in the MCP server. They are not three implementations; they are three clients of one action layer. If a feature has no CLI command and no MCP tool, it is not done.

## Architecture

```mermaid
flowchart LR
  subgraph Clients
    UI["Desktop UI<br/>(Tauri + Leptos)"]
    CLI["wisemann (wm-cli)"]
    MCP["wm-mcp<br/>stdio, loopback HTTP later"]
    AG["AI agents<br/>Claude, Cursor, scripts"]
  end
  AG --> MCP
  AG --> CLI
  UI -->|in-process| D
  CLI -->|Unix socket, wm-ipc| D
  MCP -->|Unix socket, wm-ipc| D
  subgraph D["wm-daemon (one owner of data and models)"]
    CORE["wm-core: actions, queries, tiers, errors, events"]
    SVC["store · ingest · models · retrieve · answer"]
  end
```

- **`wm-core`** defines every action and query as a typed request/response pair plus metadata (name, tier, description, JSON schema, CLI path). The registry is generated from these definitions; nothing is registered by hand in three places.
- **`wm-daemon`** owns SQLite, LanceDB, the loaded models and the job queue. The desktop app embeds it in-process. `wisemann daemon` runs it headless with the same data folder. Only one daemon runs per data folder (lock file); a second launch connects to the first.
- **`wm-cli`** and **`wm-mcp`** depend only on `wm-types`, `wm-core` (registry only), `wm-ipc` and `wm-i18n`. They never link llama.cpp, LanceDB or SQLite, so they stay small and start in milliseconds.
- **Tauri commands** are thin adapters over `wm-core`, not a separate contract. The command and event tables in `02` ("App interface contract") are the *initial action set*; they live in `wm-core` and are exposed to the UI, CLI and MCP alike.
- **Transport.** A Unix domain socket, mode 0600, in a 0700 folder, newline-delimited JSON-RPC 2.0. The same transport carries events as notifications. No TCP listener in the MVP. Spike S1 (30 Nov 2026, macOS 26.6, ad-hoc signed with the sandbox entitlements) showed that a sandboxed app can bind a socket inside its container and an unsandboxed terminal CLI can connect to it; the only obstacle is the 104-byte path limit, since the full container data path is too long. So: the sandboxed app binds `$HOME/tmp/wm.sock` (`~/Library/Containers/app.craftmann.wisemann/Data/tmp/wm.sock`); a headless daemon binds `<data dir>/run/wm.sock`; clients try the container path first, then the data path; `WISEMANN_SOCKET` overrides both. No App Group (and no Team ID) is needed.
- **Parity gate.** A CI test walks the registry and fails if any action lacks a CLI command, an MCP tool, a Fluent description key (en and vi) or a tier.

## Functional requirements

| ID | Requirement | Acceptance criteria |
| --- | --- | --- |
| FR-AGT-01 | One action layer: every action in `02`'s command table is defined once in `wm-core` and reachable from UI, CLI and MCP. | Parity test passes: registry actions = CLI commands = MCP tools (minus the explicit allow-list in `wm-core/parity.toml`, which starts empty). |
| FR-AGT-02 | CLI `wisemann` with sub-commands that mirror the actions (`wisemann collection list`, `wisemann ask "…" --collection <id>`), `--json` output on every command, stable exit codes mapped from `AppError` codes, shell completions. | Each command prints human text by default and a documented JSON shape with `--json`; exit codes match the table below. |
| FR-AGT-03 | MCP server `wm-mcp` (stdio; launched by `wisemann mcp`) exposing every action as a tool with JSON schema, plus resources for collections and cited passages. | An MCP client lists the tools, calls `collection_list` and `ask`, and receives structured results with citations. |
| FR-AGT-04 | Agent access is **off by default**. Settings › Agents & CLI has one master switch. While off, the socket rejects every client except the desktop app itself, with `AGENT_ACCESS_OFF`. | Fresh profile: `wisemann status` says agent access is off and exits 20; after switching on, it succeeds. |
| FR-AGT-05 | Permission tiers per action: **Free**, **Read content**, **Confirm**, **Blocked** (table below). The user can raise or lower the tier of each action in Settings. | Changing a tier takes effect on the next call without restart; the default table is covered by a test. |
| FR-AGT-06 | Client approval: a client is identified by the name it declares plus its executable path as the kernel reports it (`proc_pidpath`). A new client is registered as *waiting* and refused with `CLIENT_NOT_APPROVED` until the user approves it in Settings (optionally also allowing it to read passages without asking each time). Approved clients are listed and removable. | A new client is refused until allowed; the same name from another path is a different client; "Remove" revokes it on the next call. |
| FR-AGT-07 | Confirm-tier actions wait in a queue the app shows as a dialog with exactly what will run (the call's arguments); the app answers through the app-only actions `confirmation_list` and `confirmation_answer`. No answer within 5 minutes means "no". | An agent calling `settings_set` blocks until the user answers; denial or timeout returns `CONFIRMATION_DENIED` and changes nothing. |
| FR-AGT-08 | Activity log of agent calls (time, client, action, result code). It never stores questions, answers or document text. | Log file contains ids and codes only (CI grep test on a sample run). |
| FR-AGT-09 | Search without generation: `search` returns ranked passages with citations and spans, so an agent can use its own model. `ask` runs the local model and returns the cited answer. | Both return the same `PassageCard` shape; `search` never loads the answer model. From 0.2.3 (amended 9 Dec 2026) the shape carries `recognised: bool`, true when the passage text came from OCR (`02` FR-COL-08), so an agent can treat it as possibly containing mistakes. |
| FR-AGT-10 | Events for long jobs (indexing, model download, answer stream) are available to clients as notifications and in the CLI as `--follow`. | `wisemann collection reindex --follow` prints progress until done. |
| FR-AGT-11 | `wisemann agent-reference` prints a Markdown reference of all commands and tools generated from the registry; a Claude Code plugin (`plugins/wisemann`) ships skills that use it. | Output matches the registry (snapshot test). |
| FR-AGT-12 | The Agents & CLI settings screen shows status, the config snippet to copy, approved clients, the tier table and recent activity. | Matches the canvas artboard `Settings-agents`. |

## Tiers

| Tier | Meaning | Default actions |
| --- | --- | --- |
| **Free** | No document content, no side effects beyond reads of metadata | `system_info`, `settings_get`, `agent_status`, `agent_client_list`, `agent_activity_list` (M1); later `collection_list`, `collection_sources`, `collection_problems`, `model_list`, `catalog_list`, `thread_list`, `engine_status` |
| **Read content** | Returns text from the user's documents or history; shown in the activity log; approved per client | `search`, `ask`, `thread_get`, `thread_search`, `get_passage`, `export_answer` |
| **Confirm** | Changes state; needs an on-screen confirmation each time | `settings_set` (M1; a partial patch such as `{"theme": "dark"}`, and agents can never change the `agent_access` or `tool_policy` keys even when the user confirms); later `collection_create`, `collection_rename`, `collection_delete`, `source_add`, `source_remove`, `reindex`, `model_download`, `model_remove`, `model_load`, `engine_set` |
| **Blocked** | App only: never callable by agents, and not exposed as a CLI command or MCP tool. This is the one deliberate exception to FR-AGT-01 (an agent must not be able to change its own permissions). | `wipe_all`, `agent_client_approve`, `agent_client_remove`, `agent_activity_clear`, `confirmation_list`, `confirmation_answer`, and the `agent_access` and `tool_policy` settings keys |

`ask_cancel`, `model_pause`, `model_unload` and `source_set_watching` are Free: they only stop or pause work. A user can lower any tier except Blocked.

## How a call is decided

`wm_core::call` is the only entry point. The desktop app (the user at the keyboard) runs directly. A socket client goes through, in order:

1. Is **agent access** on? If not, `AGENT_ACCESS_OFF`, before anything else is looked at.
2. Is this **client approved**? If not, `CLIENT_NOT_APPROVED` (it is registered as waiting).
3. Does the action exist? `UNKNOWN_ACTION`.
4. The user's **per-action override** (`tool_policy`: allow, ask, block), else the tier default: Free runs, Read content runs for clients allowed to read, Confirm asks, Blocked is denied. A Blocked action can't be overridden.
5. Ask means a confirmation: `CONFIRMATION_DENIED` on no or timeout.

Every socket call is logged by code (who, which action, how it ended), never with its arguments or results, and the log keeps 30 days.

For development only, a **debug build** started with `WISEMANN_DEV_AUTO_APPROVE=1` approves every client and confirmation, so the CLI can be tried without a UI. Release builds ignore the variable.

## Privacy

- **Agent access is a choice to share.** A cloud-hosted agent that calls `search` or `ask` receives document text. The first-run approval dialog and the Settings screen say so in plain words: "This app will see passages from your documents. If it runs in the cloud, they leave your computer." This is the one place the "nothing leaves your machine" promise depends on the user's choice of agent, so the copy is reviewed with the privacy settings.
- The socket and MCP transports are local only (Unix socket, stdio). NFR-PRIV-01 is unchanged: the app itself opens no outbound connection beyond model downloads and localhost engines.
- The log, the CLI and MCP error messages never contain document text or questions.
- Future HTTP transport (loopback only, bearer token, off by default) is out of scope for 0.1.0.

## CLI sketch

```
wisemann status                       daemon, models, agent access
wisemann collection list|create|rename|delete
wisemann source add <collection> <path>…
wisemann collection reindex <collection> [--follow]
wisemann ask "<question>" -c <collection> [--filter type=pdf] [--strict|--no-strict] [--json]
wisemann search "<query>" -c <collection> [--top 8] [--json]
wisemann history list|search|show|export
wisemann model list|catalog|download|remove|load|unload
wisemann engine get|set
wisemann settings get|set <key> [value]
wisemann daemon                       run headless
wisemann mcp                          run the MCP server on stdio
wisemann agent-reference              Markdown reference
wisemann completions <shell>
```

Exit codes: 0 ok, 1 internal, 2 invalid input, 3 not found, 4 permission or sandbox (`PERMISSION_DENIED`), 5 model or engine (`MODEL_MISSING`, `MODEL_OOM`, `ENGINE_UNREACHABLE`), 6 disk or network (`DISK_FULL`, `NETWORK_DISABLED`), 7 cancelled or denied (`CANCELLED`, `CONFIRMATION_DENIED`), 20 agent access off or client not approved.

## MCP tools

One tool per action, named like the action (`collection_list`, `ask`, `search`, …), with the tier in the tool annotations (`readOnlyHint` for Free and Read content). Resources: `wisemann://collections`, `wisemann://collection/<id>/problems`, `wisemann://passage/<id>`. `ask` streams progress notifications and returns the final answer with its citations as structured content, never uncited text (same rule as the UI: an answer without citations is a `not_found` result).

## Milestone impact

| Milestone | Addition |
| --- | --- |
| M0 | `wm-core` registry with two actions (`system_info`, `agent_status`), `wm-ipc`, `wm-daemon` skeleton, `wm-cli` (`status`, `agent-reference`, `completions`), `wm-mcp` (`system_info`), the parity test, and the sandbox/socket spike (done, S1). |
| M1 | Settings actions with tiers; agent access switch and client approval store (FR-AGT-04 to FR-AGT-06, FR-AGT-08). |
| M2 to M4 | Each task adds its actions with CLI and MCP bindings and tests (FR-AGT-01, FR-AGT-09, FR-AGT-10). |
| M5 | Settings › Agents & CLI screen and the confirmation dialogs (FR-AGT-07, FR-AGT-12), per the canvas. |
| M6 | Activity log hardening, agent-reference snapshot, Claude Code plugin (FR-AGT-11), socket permission tests. |
| M7 | CLI and MCP binaries inside the bundle, signed and notarized with the app; `wisemann` symlink instructions in the README. |

## Open questions

- [x] Sandbox: a CLI started from Terminal reaches the app's socket in its container (spike S1, see `docs/development/spikes.md`). Re-check with the Developer ID signature and hardened runtime in M7.
- [ ] Should `ask` over MCP be Read content (default) or also require per-call confirmation for the first call of a session?
- [ ] OpenAI-compatible local HTTP API: keep in v1 (proposed) or add to 0.2?

## Amendments to other documents

Applied together with this file:

- `02` Scope: "Local OpenAI-compatible API and MCP server" is split: **MCP server and CLI move into the MVP**; the OpenAI-compatible HTTP API stays out.
- `02` App interface contract: Tauri commands are adapters over `wm-core` (this file); events also flow to CLI and MCP clients.
- `02` Workspace layout: adds `wm-core`, `wm-ipc`, `wm-i18n`, `wm-daemon`, `wm-cli`, `wm-mcp`; uses `apps/desktop` and `apps/ui` in place of `src-tauri/` and `ui/`; `design/` renamed from the package folder.
- `02` Build plan: M0 to M7 carry the additions in "Milestone impact"; M0 and M7 sign locally with `packaging/macos/release.sh` rather than in CI.
- `02` NFR table: adds NFR-PRIV-04 (agent access off by default) and NFR-PERF-08 (`wisemann status` ≤ 100 ms).
- `01` After the MVP: "local API and MCP" becomes "local OpenAI-compatible API".
- `03` Not yet designed / screens: adds `Settings-agents` and the two agent confirmation dialogs (requested on the canvas).
