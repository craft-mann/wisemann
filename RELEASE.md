# Releasing WiseMann

Releases are built, signed and notarized locally by the maintainer. CI never holds Apple secrets.

```sh
export CM_SIGN_IDENTITY="Developer ID Application: NAME (TEAMID)"   # or WM_SIGN_IDENTITY
export APPLE_API_KEY_ID=... APPLE_API_ISSUER=... APPLE_API_KEY_PATH=/path/AuthKey.p8
make release        # bundle (Hardened Runtime) -> DMG -> notarize + staple -> verify -> SHA-256
```

Output: `target/bundle/WiseMann-<version>-arm64.dmg` and `.sha256`. The version comes from `[workspace.package]` in `Cargo.toml`.
Publishing stays manual, after trying the DMG: tag, then `gh release create vX.Y.Z <dmg> <dmg>.sha256`.

Before `make release`:

1. Version and `CHANGELOG.md` updated; working tree clean; `make check` and `make deny` pass.
2. Licence notices up to date: if `Cargo.lock` changed, run `python3 scripts/third-party-licenses.py` and commit `THIRD_PARTY_LICENSES.md` (the bundle script copies it, `LICENSE` and `NOTICE` into the app).
3. Quality and performance numbers below re-measured if the pipeline changed.

## Checklist (spec 02, "Release checklist")

Status for **0.1.0** (the DMG was signed, notarized and stapled on 2 Dec 2026).

- [x] Signed, notarized, stapled. `spctl -a -t open --context context:primary-signature -vv` reports "Notarized Developer ID"; the `.sha256` matches the DMG. Still to do on a clean Mac that has never run a WiseMann build.
- [ ] Eval and performance reports within targets. **Not all met**, see below.
- [ ] Manual pass on the floor machine (M1, 8 GB): onboarding to first cited answer in under 10 minutes. Not done.
- [x] Every canvas screen and state checked in light, dark, English and Vietnamese: `tests/manual/ui-sweep.js` (22 states) in a browser with `?demo=1`. Run on light/English and dark/Vietnamese; run the other two before release.
- [ ] VoiceOver pass on onboarding, ask and settings. Every control has an accessible name (the sweep checks this); a real VoiceOver pass is still manual.
- [x] Changelog: `CHANGELOG.md`. Licences: `cargo deny` passes; check the About screen lists them.

## Measured against the spec (2 Dec 2026, Apple Silicon)

| Requirement | Result | Target |
| --- | --- | --- |
| NFR-PERF-01 startup to interactive (logged by the app) | about 170 ms | 1.5 s |
| NFR-PERF-03 hybrid search at 100,000 passages, reranker excluded (`crates/wm-retrieve/tests/scale.rs`, run with `--ignored`) | p95 47 ms | 400 ms |
| NFR-PERF-05 idle memory, app | 114 MB | 250 MB |
| NFR-PERF-06 bundle size | 295 MB (DMG 117 MB) | 60 MB, **not met**; accepted for 0.1.0, both binaries embed llama.cpp and LanceDB; folding the daemon into the app is the first step |
| NFR-PERF-08 `wisemann status` | about 0 s | 100 ms |
| NFR-QUAL-01 citation precision (Qwen3 8B + reranker, SQuAD 2.0) | 89.7% of 29 | 95%, **not met** |
| NFR-QUAL-02 unanswerable questions | off-topic 30/30; false-premise 40% | 90%, **not met** for false-premise |
| NFR-PERF-02, 04, 07 time to first token, indexing pages/s, frame time | not measured | |

Sample sizes are small and single-seed; see `docs/development/m4-notes.md`.

## Making the repository public (once)

1. Settings, Security: turn on **Private vulnerability reporting** (SECURITY.md and the code of conduct send reports there), and Dependabot alerts.
2. Make the repository public. GitHub only allows rulesets on public repositories (or a paid plan).
3. Apply the branch and tag rules: `scripts/apply-rulesets.sh` (add `--check` first to see what exists). Repository admins can still push to `main`; everyone else goes through pull requests.
4. Settings, General: turn on "Automatically delete head branches"; leave "Allow merge commits" off to match the linear-history rule.
5. Add the topics and description (for example: `rust`, `tauri`, `macos`, `local-first`, `rag`, `mcp`) and publish the draft release.
