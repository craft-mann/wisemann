# WiseMann specs

Drop this folder into the repo as `specs/`, next to `design/`. Claude Code should read these before starting any milestone.

| File | What | Read when |
| --- | --- | --- |
| `01-product-vision.md` | Why WiseMann exists, who it's for, principles | Once, before starting |
| `02-mvp-functional-technical-spec.md` | **Source of truth**: scope, FR/NFR requirements with acceptance criteria, architecture, data model, pipelines, models, app interface, packaging, testing, build plan | Before every milestone and pull request |
| `04-agent-interface.md` | CLI, MCP server, action layer, permission tiers, agent privacy (amends `02`) | Before every milestone; every task adds CLI and MCP bindings |
| `03-screen-inventory.md` | Every canvas screen, its route, states and requirement ids | When building UI (milestone M5) |

## Source of truth, in order

1. `04-agent-interface.md` for the CLI, MCP, action layer and agent privacy; then `02-mvp-functional-technical-spec.md` for behaviour and technical choices.
2. The design canvas (https://claude.ai/artifact/9UuZoZE88JWr9AxqmTypq7) for layout and copy.
3. `design/DESIGN.md` and `design/CLAUDE.design.md` for tokens, components and UI rules.
4. `01-product-vision.md` for intent when something above is silent.

If two sources disagree, follow the higher one and note the conflict in the pull request.

## Conventions for Claude Code

- Reference requirement ids (`FR-ASK-03`, `NFR-PERF-02`) in commit messages, pull request titles and test names.
- One pull request per numbered task in the build plan; a milestone is done when its done criteria pass in CI.
- Don't change these files to make a test pass; propose the change in the pull request description instead.

## Live versions

- MVP spec (editable doc): https://claude.ai/artifact/NxWDixdLpv24LdE5dDX5W4
- Product vision (editable doc): https://claude.ai/artifact/5uMV7h61zYrRw7pvPyctAL
- Design system: https://claude.ai/artifact/LBGWRKSrQExC3p9gq1bow7

These Markdown files are a snapshot from 30 Nov 2026; the docs above may move on. Re-export when they change.
