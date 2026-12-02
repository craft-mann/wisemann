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
2. The design canvas (the `*.dc.html` names in `03-screen-inventory.md`) for layout and copy. Its renders are in `docs/images/` and the exported tokens and CSS are in `design/`.
3. `design/DESIGN.md` and `design/CLAUDE.design.md` for tokens, components and UI rules.
4. `01-product-vision.md` for intent when something above is silent.

If two sources disagree, follow the higher one and note the conflict in the pull request.

## Conventions for Claude Code

- Reference requirement ids (`FR-ASK-03`, `NFR-PERF-02`) in commit messages, pull request titles and test names.
- One pull request per numbered task in the build plan; a milestone is done when its done criteria pass in CI.
- Don't change these files to make a test pass; propose the change in the pull request description instead.

## About these files

These Markdown files are the specification. They were first written on 30 Nov 2026 and are kept in step with the code.
