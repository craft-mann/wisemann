# Release plan: 0.2.5

Written 29 Dec 2026, after 0.2.4 (tagged 15 Dec). **Draft: the scope in section C needs the owner's decision before work starts.** Sources: `release-plan-0.2-0.3.md`, `release-plan-0.2.3.md`, `release-plan-0.2.4.md`, `RELEASE.md`, `CHANGELOG.md` ("Unreleased") and the git log since `v0.2.4`.

## Where 0.2.4 stands

| Item | State |
| --- | --- |
| Commits after the tag | `5f6bfed` update check asks again after an upgrade; `eb6f0b3` `bundle.sh` takes build copies out of LaunchServices; `2b55336` CI removes Homebrew `openssl@4`; `eecd1aa` `wm-types` tests module moved to the end of the file |
| CI on `main` | **Red** on `2b55336`: clippy `items_after_test_module` on the newer CI toolchain. `eecd1aa` is the fix, committed locally, not pushed, not yet seen green |
| Dependabot | `reqwest-0.13.5` and `sha2-0.11.1` branches open (CLAUDE.md: upgrades go in dedicated PRs) |
| Held quality | precision 90.6% (95%), answered 83.8%, false premises 75% (90%), off-topic 100% |
| Performance | first token 7.6 s on 8B (2.5 s on 14B, 14B not run); indexing 7.1 to 7.6 pages/s (5 met); frame time not measured; bundle 300 MB at the limit |
| Never run | 8 GB Mac, macOS 14, real scans as an error rate, VoiceOver pass, the update notice against a real newer release |

## Rules for this release

- Same as 0.2.1 to 0.2.4: experiments on the **dev** split only; the **held** split runs **once**, on the final candidate, and only if the answer path changed. No eval answers in prompts. No language-specific rule without the owner's approval. A change that does not help is reverted and logged in `eval-results.md`.
- Spec changes need the owner's approval. Parity (action, CLI, MCP, UI together), English and Vietnamese strings, tokens not colours.
- Real documents are third-party data: throwaway copies, counts only.
- Nothing is pushed or released by me; I commit locally, the owner pushes (`ssh-add ~/.ssh/trung-tlt`) and runs `make release`.

## A. Already done (in `main`, unreleased)

1. Update check: the saved answer remembers which version asked, so after an upgrade the first look asks again; the line under the switch names the running version (`5f6bfed`).
2. `bundle.sh` takes the build copies out of LaunchServices so the installed app is not hidden (`eb6f0b3`).
3. CI fixes (`2b55336`, `eecd1aa`).

## B. Must do before release

| Order | Item | Days |
| --- | --- | --- |
| 1 | Push `eecd1aa`, confirm CI green on `main` (`make check`, `make deny`) | 0.5 |
| 2 | Dependabot: take `reqwest` and `sha2` in separate commits, run `cargo deny`, regenerate `THIRD_PARTY_LICENSES.md` if `Cargo.lock` changes; or close them with a reason | 1 |
| 3 | Check the update notice against a real newer release: when 0.2.5 is tagged, run 0.2.4 with the switch on and see the notice (first real test, stated untested in the 0.2.4 notes) | at release |
| 4 | UI sweep (`tests/manual/ui-sweep.js`) on the two combinations not yet run (light/Vietnamese, dark/English) | 0.5 |
| 5 | Version, changelog heading, release notes, `RELEASE.md` status, README quality table if numbers moved | 0.5 |

## C. Candidate scope, owner to choose

Taken from the open items; each is sized and says what it needs.

| Option | What | Needs | Days |
| --- | --- | --- | --- |
| C1. Small release | Section A and B only | Nothing | about 3 |
| C2. Measurements | Frame time while streaming (NFR-PERF-07); 8 GB Mac run (the owner has one); first token on 14B for a real figure | The 8 GB Mac; the 14B model download | 3 |
| C3. VoiceOver and keyboard pass | Written task script (add a folder, ask, open a citation, compare, change a setting, quit); issues table fixed in order: blocks a task, confusing, cosmetic | The owner at the machine for VoiceOver | 4 |
| C4. False-premise refusals | 75% against 90% on held. Dev experiments on the verification step only; held once | Approval of any language-specific rule | 5 |
| C5. Held-out set repair | Redesign sc-006 and sc-019 (the document states the answer); say so in the notes because the held set changes | Owner agrees the held set may change | 1 |
| C6. Bundle headroom | 300 MB at the limit. State the unit, or shrink (fold the daemon: the owner decided to keep it separate, so only if the decision changes) | Owner decision | 2 |

Recommendation: C1 plus C2 plus C5. It clears the measurement gaps that every release notes list as "not measured", fixes a badly built test, and stays low risk. C4 is the largest quality gap but is open-ended; give it its own release plan. C3 depends on the owner's time.

## D. Decisions needed from the owner

1. Which options from section C (recommendation: C1, C2, C5).
2. Dependabot `reqwest` 0.13 and `sha2` 0.11: take now or close.
3. 8 GB Mac: when it is free for the run. macOS 14 machine or VM: still none.
4. Whether to re-cut the three post-tag commits as 0.2.5 only, or also fold in anything else small.

## Exit criteria

| | Must | Nice to have |
| --- | --- | --- |
| CI green on `main`; `make check`, `make deny` pass | yes | |
| Update-check fix and `bundle.sh` fix released | yes | |
| Dependabot branches resolved (merged or closed with a reason) | yes | |
| Held-out main numbers not below 0.2.4's last measured (precision 90.6%, answered 83.8%, false premises 75%, off-topic 100%) if the answer path changed | yes | |
| Update notice seen against a real newer release | | yes |
| Frame time and 8 GB figures published, met or not met per NFR | | yes |

## Release steps

As `RELEASE.md`: version and changelog, licences, `make check`, `make deny`, `make release` (owner, with signing and notary credentials), try the DMG, tag, `gh release create v0.2.5 <dmg> <dmg>.sha256`, update the Homebrew tap only at the owner's request.
