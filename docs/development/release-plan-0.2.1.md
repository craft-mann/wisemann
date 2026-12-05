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
