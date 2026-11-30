# CLAUDE.md

Guidance for AI coding tools (and a quick map for people) working in WiseMann: a free, Apache-2.0, offline desktop assistant that answers questions from your own documents with every answer cited. Tauri 2 + Leptos UI, Rust core, macOS 14+ on Apple Silicon. Part of the CraftMann family; the repo follows the layout of `craft-mann/capturemann`.

## Read first

1. `specs/README.md`, then `specs/04-agent-interface.md` (CLI, MCP, action layer, agent privacy), `specs/02-mvp-functional-technical-spec.md` (behaviour, source of truth) and `specs/03-screen-inventory.md` (UI work).
2. `design/DESIGN.md` and `design/CLAUDE.design.md` before any UI, brand or icon change.
3. `specs/01-product-vision.md` when something above is silent.

Spec rules: if two documents disagree, follow the higher one in `specs/README.md` and raise the conflict in the PR. IDs (`FR-ASK-03`, `NFR-PERF-02`, `FR-AGT-01`) are stable: cite them in commits, PR titles and test names. Don't edit specs to make a test pass; propose the change in the PR.

## Architecture (big picture)

- **One action layer.** Every user-facing action is defined once in `wm-core` (name, tier, description key, CLI path, JSON schema). The desktop app (in-process), the CLI `wisemann` and the MCP server `wm-mcp` are three clients of it, so GUI, CLI and agents share behaviour, permissions and errors. **Every task adds the action, its CLI command, its MCP tool and its UI together; nothing is UI-only.** `cargo test -p wm-cli --test parity -p wm-mcp --test parity_and_e2e` fails when a binding is missing.
- **`wm-daemon` owns data and models** (SQLite, LanceDB, loaded models, job queue). The app embeds it; `wm-daemon` runs it headless. `wm-cli` and `wm-mcp` depend only on `wm-types`, `wm-core` (registry only), `wm-ipc` and `wm-i18n`, never on engines or stores.
- **Agent access is off by default** (`settings.json` `agent_access`). Socket clients get `AGENT_ACCESS_OFF` until the user switches it on, then `CLIENT_NOT_APPROVED` until the user approves that client (name + executable path); Confirm-tier actions wait for an on-screen confirmation. The decision lives in `wm_core::call`/`gate`. Blocked-tier actions are app-only and have no CLI command or MCP tool (the one exception to parity). Tiers: Free, Read content, Confirm, Blocked. Agents never see document text in logs.
- **Cited or silent.** Never show uncited model text as an answer; no citations means `not_found`.
- **Local and private.** One `net` module owns all outbound traffic (allow-list). Socket and stdio only for agents. No telemetry; `deny.toml` bans analytics crates.
- **UI** talks to the core only through commands that are adapters over `wm-core`. Tokens, components and strings come from `design/` (see `design/CLAUDE.design.md`).

## Layout

`apps/desktop` (Tauri), `apps/ui` (Leptos/Trunk), `crates/wm-*`, `design/` (tokens, CSS, icons, fonts, Fluent), `specs/`, `packaging/macos` (bundle, entitlements, local release script), `fixtures/docs`, `eval/`, `plugins/wisemann`, `tests/manual`, `verification`.

## Commands

- Real-model tests (`wm-engine-llama`, `wm-daemon --test ask`) skip themselves unless the models are in `~/.wisemann-dev/models` (`wisemann model download bge-m3-q8_0 qwen3-4b-q4_k_m` with `WISEMANN_DATA_DIR=~/.wisemann-dev`). `wm-eval` measures answer quality on SQuAD 2.0 (`eval/fetch.sh` first).
- `make check` = `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo nextest run --workspace --locked`. `make deny` runs `cargo deny check`.
- Try the CLI and MCP against a throwaway profile (agent access is off, and every new client waits for approval, unless you use a debug build with the dev switch): `export WISEMANN_DATA_DIR=$(mktemp -d) WISEMANN_DEV_AUTO_APPROVE=1; cargo run -p wm-daemon &` then `echo '{"agent_access": true}' > $WISEMANN_DATA_DIR/settings.json; cargo run -p wm-cli -- status`. `WISEMANN_SOCKET` overrides the socket path.
- Regenerate design outputs: `python3 design/gen.py design` (never hand-edit generated files).
- Release is signed locally by the maintainer with `packaging/macos/release.sh`; CI never holds Apple secrets.

## Constraints

- Apache-2.0; no GPL/AGPL in shipped binaries (`cargo deny`).
- `unsafe_code` is forbidden workspace-wide; platform FFI goes in a dedicated crate that opts out with a documented reason.
- Every visible string from Fluent in both `en` and `vi` (key parity is tested). No hex colours or px font sizes in views: tokens and `wm-*` classes only.
- Errors use `wm_types::ErrorCode`, mapped to CLI exit codes (spec 04).
- Logs hold ids, timings and error codes, never document text, questions or answers.
- Pin versions in `Cargo.lock`; upgrade in dedicated PRs. Tauri 2.12.x, Leptos 0.8.x (not 0.9), `llama-cpp-2` and LanceDB pinned exactly when they land (M3/M4).
