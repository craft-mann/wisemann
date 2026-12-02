# Contributing to WiseMann

Thanks for helping. WiseMann is a free, Apache-2.0, offline macOS assistant that answers from your own documents,
with every answer cited. It is mostly built by its maintainer, so please open an issue to talk about a larger
change before you write it.

By contributing you agree your work is released under the [Apache-2.0 licence](LICENSE), and you agree to follow
the [code of conduct](CODE_OF_CONDUCT.md). Security problems go through [SECURITY.md](SECURITY.md), not public
issues.

## Read first

1. [`CLAUDE.md`](CLAUDE.md): the repo map and the rules (written for AI coding tools, and good for people).
2. [`specs/`](specs/README.md): the product spec. Requirement ids (`FR-ASK-03`, `NFR-PERF-02`) are stable: cite
   them in commits and pull requests.
3. [`design/DESIGN.md`](design/DESIGN.md) before any UI, brand or icon change.

## Set up

You need macOS 14+ on Apple Silicon, then:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk cargo-nextest cargo-deny cargo-audit
cargo install --locked tauri-cli --version "^2.12"
make check     # fmt, clippy -D warnings, tests
make deny      # licences and advisories
```

Some tests need the real models and skip themselves without them (see `CLAUDE.md`, "Commands").

## The rules that matter

- **One action layer.** Every user-facing action is defined once in `wm-core` and exposed three ways: the app,
  the `wisemann` CLI and the MCP server. A change adds the action, its CLI command, its MCP tool and its UI
  together. `cargo test -p wm-cli --test parity -p wm-mcp --test parity_and_e2e` fails when one is missing.
- **Cited or silent.** Never show uncited model text as an answer. No citations means "not found".
- **Local and private.** No telemetry, and no new outbound connection: all network traffic goes through the one
  allow-listed module. Logs hold ids, timings and error codes, never document text, questions or answers.
- **Strings in two languages.** Every visible string comes from Fluent files in both `en` and `vi`. A test checks
  that the keys match.
- **Design tokens.** No hard-coded colours or pixel font sizes in views; use the tokens and `wm-*` classes. Do
  not edit generated files in `design/`; run `python3 design/gen.py design`.
- **No `unsafe` code** in the workspace, except in a dedicated crate with a documented reason.
- **Errors** use `wm_types::ErrorCode`, mapped to CLI exit codes.
- **Licences.** No GPL or AGPL in what ships (`cargo deny` enforces it). If you change `Cargo.lock`, regenerate
  the notices: `python3 scripts/third-party-licenses.py`.

## Pull requests

- Keep one change per pull request, with tests. A bug fix starts with a test that fails.
- `make check` must pass. Run `make deny` if you touched dependencies.
- Describe what changed and why; link the issue and cite the requirement ids.
- If a spec and the code disagree, raise it in the pull request instead of editing the spec to make a test pass.
- UI changes: say how you checked light, dark, English and Vietnamese (`tests/manual/ui-sweep.js` does this in
  a browser with `?demo=1`).

## How `main` is protected

`main` only takes pull requests that pass CI (`check (macOS arm64)`: fmt, clippy, tests, `cargo deny`, `cargo audit`)
with one approval and no open review threads, merged by squash or rebase so history stays linear. Force pushes and
deletion are blocked, and so are moving or deleting release tags (`v*`). Maintainers can bypass this for their own
work. The rules live in [`.github/rulesets/`](.github/rulesets/) and are applied with `scripts/apply-rulesets.sh`.

## Reporting bugs and ideas

Use the issue templates. For a wrong or missing answer, say which question you asked, what you expected, and
whether the answer cited the right passage. Never attach private documents; describe or reproduce the problem
with a sample file.
