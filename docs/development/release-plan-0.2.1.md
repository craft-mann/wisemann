# Release plan: 0.2.1

Written 5 Dec 2026, after 0.2.0. A small release: fix what the 0.2.0 held-out run showed, change nothing else. Numbers come from `docs/development/eval-results.md`.

## Rules for this release

- Experiments run on the **dev** split only. The **held** split is run **once**, on the final candidate.
- No eval answers in prompts. No language-specific rule (for example "skip the check for Vietnamese") without the owner's approval; if the evidence points to one, stop and ask.
- A fix that does not help is reverted and logged in `eval-results.md`, like experiment 9.
- No spec edits. No new features. Action, CLI, MCP and UI parity rules still apply if anything user-visible changes.

## Where 0.2.0 stands (held-out)

| Measure | 0.2.0 | Target |
| --- | --- | --- |
| Citation precision | 92.3% | 95% |
| Answerable questions answered | 67.6% (English 75.9%, **Vietnamese 3 of 8**) | not set |
| False-premise "not found" | 62.5% | 90% |
| Latency, median / p95 | 9.8 s / 12.6 s | 6.5 s (0.1.0) |

## Work items, in order

### 1. Vietnamese answered 3 of 8 (the main fix)

Six Vietnamese misses had the right passage first and a correct draft; the answer was removed afterwards. Suspected cause: the final YES/NO check (Careful mode) is unreliable in Vietnamese. Not proven.

1. Run the 12 Vietnamese dev questions with the check **off**, then **on**. Same model, `--rerank`, `--verbose`. About 10 minutes.
2. Read the `misses` for what removed each answer (check, verifier, fragment rule).
3. Decision:
   - Check is the cause and a prompt or threshold change that is the same for every language fixes it: try it on dev (all languages, so English precision is watched too).
   - Check is the cause and only a Vietnamese-specific rule helps: **stop and ask the owner.**
   - Check is not the cause: find the stage that is, repeat from step 2.
4. Done when Vietnamese answered on dev improves clearly with English precision not worse by more than one question.

### 2. Short correct answers removed

`ct-016`, `vi-008`, `vi-018` were correct and short, and were removed by something other than the fragment rule. Find the stage from the verbose output; fix only if it is a clear bug, not a threshold dance. Report the stage even if no fix follows.

### 3. Contract questions where the passage ranks 7th or lower

`ct-002`, `ct-017`, `ct-026` (defined terms in contracts). Look at what the query and passage look like to the retriever before choosing between more passages shown (costs latency), a better query, or leaving it for 0.3. Default if unclear: leave it, document it.

### 4. Housekeeping (no eval needed)

- The five Dependabot pull requests: review each; merge or close with a reason.
- Private vulnerability reporting on GitHub (owner action, settings page).
- Spec line for the app size (NFR-PERF-06, 60 MB vs about 297 MB): draft the amendment text for the owner to approve. Not applied by me.

## Exit criteria

| | Must | Nice to have |
| --- | --- | --- |
| Vietnamese answered (held) | clearly above 3 of 8 | near English (75%) |
| Citation precision (held) | not below 92.3% | 95% |
| False-premise "not found" (held) | not below 62.5% | 90% |
| Off-topic "not found" | 100% stays | |
| Latency median (held) | not above 9.8 s | toward 6.5 s |
| `make check` | passes | |

If item 1 cannot meet "must" without a language-specific rule the owner declines, 0.2.1 ships without it, with the Careful-mode advice kept in the known limits.

## Release steps

Same as 0.2.0: version bump, changelog, release notes with the held-out table (including numbers that got worse), `RELEASE.md` checklist; owner runs `make release`, pushes, tags, updates the tap and website. I commit locally only.

## Not in 0.2.1 (listed so nobody asks)

PDF continuous scroll, scanned-document OCR, macOS 14 viewer checks, the 8 GB Mac run: all stay with 0.3 as in `release-plan-0.2-0.3.md`. Latency work beyond not getting worse is also out unless item 1 happens to lower it.

## Risks

- Dev set for Vietnamese is 12 questions; one question is 8 points. Treat gaps under 2 questions as noise and say so.
- A check change that helps Vietnamese may let wrong English answers through (precision falls). The false-premise count is the early warning.
- The held-out run is single-shot; if it disagrees with dev, report both, do not tune on it.

## Step 4 results (7 Dec 2026)

### Dependabot pull requests (reviewed, none merged)

| # | Change | CI | Recommendation |
| --- | --- | --- | --- |
| 1 | `actions/checkout` 4 to 7 | all pass, including CodeQL | Merge. CI already ran on it. |
| 2 | `toml` 0.9 to 1.2 | pass | Merge. Used only to read the model list in `wm-models`. The lockfile diff also moves `syn` 3 to 2 (a downgrade of a build-time crate), which is unusual but passes. |
| 3 | `reqwest` 0.12 to 0.13 | pass | Hold for a dedicated change. It adds `aws-lc-rs` / `aws-lc-sys` (C crypto) to the app that does all outbound traffic: check `cargo deny`, binary size and the notarized build before merging. |
| 4 | `ulid` 1 to 3 | **fails**: `Ulid::new` no longer exists (`wm-store`) | Do not merge as is. Needs a code change (new constructor name); small, can go in 0.2.1 if wanted, otherwise close and let it come back. |
| 5 | `sha2` 0.10 to 0.11 | pass | Merge after a local `make check`: it hashes models and documents, so a silent change would be bad; CI passes. |

Order if all go: 1, 2, 5, then 4 after the fix. 3 stays out of 0.2.1.

### Spec amendment, for the owner to approve (not applied)

`specs/02-mvp-functional-technical-spec.md`, NFR-PERF-06, line 117. Now:

> | NFR-PERF-06 | App bundle size, without models | ≤ 60 MB |

Proposed:

> | NFR-PERF-06 | App bundle size, without models | ≤ 300 MB (60 MB is a stretch goal) |

Reason to put in the pull request: the app and the headless `wm-daemon` each embed llama.cpp (with Metal kernels) and LanceDB; the daemon stays a separate binary (owner decision, 0.2.0), so the bundle is about 297 MB (DMG 123 MB). The earlier plan's 160 MB figure is not reachable without folding the daemon into the app. Related text to change with it: `RELEASE.md` line 40 and the "Bundle size" row of the 0.2 plan.

### Private vulnerability reporting

Owner action: GitHub, repository Settings, Code security, "Private vulnerability reporting", Enable. `SECURITY.md` already says reports go privately; once enabled, it can name the Security tab as the channel.
