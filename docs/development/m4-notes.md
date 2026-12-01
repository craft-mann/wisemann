# M4 notes: retrieval and answers (first working version)

Written 30 Nov 2026. The loop works end to end on this machine with the real models: index, embed with BGE-M3, retrieve, generate with Qwen3 4B on Metal, verify every sentence, persist the thread. Run it yourself:

```sh
export WISEMANN_DATA_DIR=$HOME/.wisemann-dev WISEMANN_DEV_AUTO_APPROVE=1   # debug build only
cargo run -p wm-daemon &                                                   # then, once:
echo '{"agent_access": true}' > $WISEMANN_DATA_DIR/settings.json
wisemann model download bge-m3-q8_0 && wisemann model download qwen3-4b-q4_k_m
wisemann collection create Demo && wisemann source add Demo fixtures/docs
wisemann ask Demo "How many days of annual leave do employees get?"
wisemann ask Demo "Bao nhiêu ngày nghỉ phép hàng năm?"      # answered in Vietnamese, cites the English handbook
wisemann ask Demo "Who is the CEO?"                         # Not found in your documents.
```

## What each requirement does today

| Requirement | State |
| --- | --- |
| FR-ASK-03 every sentence cited | Prompt asks for `[n]`; `wm_answer::verify` drops any sentence without a valid citation (strict mode). |
| FR-ASK-04 strict mode, not found | Unsupported sentences are removed; nothing left means `not_found` with **no text at all**. Retrieval returning nothing skips the model entirely. Tested with real unanswerable questions. |
| FR-ASK-05 span highlight | Each card carries the whole passage and the best-matching sentence as offsets; a test checks the span covers the supporting sentence. |
| FR-ASK-08 follow-ups | The last two turns go into the prompt, and a short follow-up is searched together with the previous question. Tested ("Is remote work allowed?" then "Who has to approve it?"). |
| FR-ASK-09 answer language | Follows the question's language. Tested: Vietnamese question, English handbook, Vietnamese answer, correct citation. |
| FR-HIS-01/02 history | Threads, messages and citations persist; `thread list --query` searches them. A card whose file changed since reports `file_changed` and shows no stale text. |
| FR-ASK-02 streaming and stop | **Not yet.** The engine streams pieces and supports stopping; the action returns the finished answer. Streaming needs the event channel to the UI (M5). |
| FR-ASK-07 filters, FR-ASK-06 open at passage, FR-ASK-10 error banner, FR-ASK-11 export | Not yet. |

## Deviations from the spec

| Spec says | Built | Why |
| --- | --- | --- |
| LanceDB for vectors and full-text | Vectors in LanceDB (`wm-retrieve::VectorIndex`, `$DATA/vectors`, one table per embedding model); full-text stays in SQLite FTS5 (unicode61, diacritics removed so "nghi phep" finds "nghỉ phép") | Owner decision (1 Dec 2026): LanceDB for vectors. Keyword search stays in FTS5 because it already handles Vietnamese diacritics and joins to the passage tables in one query; LanceDB's own FTS index is not needed. SQLite is the source of truth: `passage_vec` is now only a ledger of which passages are embedded (cascades with passages, drives the backfill queue), and index entries are checked against SQLite before use, then pruned when idle. Spec says `lancedb` 0.40.x; 0.42.1 is pinned because 0.26 pulled in `heapless`/`lru` advisories. **Not yet measured** against NFR-PERF-03 (400 ms at 100,000 passages). |
| Rerank top 40 down to 8 with bge-reranker | Not built; top 8 of the fused list go straight to the model | The reranker needs rank pooling in the engine. It will also replace the verifier's scorer. |
| Verifier scores (sentence, passage) with the reranker, threshold 0.30 | Scores with the larger of word overlap and BGE-M3 similarity (0.35 floor, 0.70 full), threshold 0.5 | Word overlap is exact for same-language answers; embeddings cover cross-language answers. Thresholds are first guesses checked on 12 fixture questions, not tuned on an eval set. |
| Hybrid top 40 | Top 30 per list | Arbitrary; tune with the eval set. |

## Not done, and what it blocks

- **No evaluation set yet.** NFR-QUAL-01/02 (95% citation precision, 90% not-found) can't be claimed. You chose "I research public sets"; that is the next piece of M4 work. Until then, treat every number above as anecdotal: 12 hand-written questions over 10 tiny files.
- A 4B model slipped once: asked what the travel policy says about receipts, it cited the flights sentence and then said receipts weren't covered, though a different section states them. The verifier kept the sentence because the flights part was supported. Larger models should do better, and the eval will show how much. A sentence-level split of clauses ("..., but ...") in the verifier is worth trying.
- Models load on first use and are never unloaded (idle unload is M6). Each `ask` rebuilds a context; fine now, measure later.
- `ask` waits for the full answer. A long answer on a small Mac will make the CLI look stuck until streaming exists.

## First evaluation numbers (30 Nov 2026, SQuAD 2.0 dev, 3 articles, 60 questions, Qwen3 4B, M4 Pro)

Small sample, one seed: indicative only. Reproduce with `eval/fetch.sh && cargo run --release -p wm-eval -- --articles 3 --per-article 20 [--rerank]`.

| | Target | No reranker | With reranker |
| --- | --- | --- | --- |
| Not-found correctness (NFR-QUAL-02) | 90% | 53.3% | 53.3% |
| Citation precision (NFR-QUAL-01) | 95% | 90.5% | 85.7% |
| Answerable questions answered | n/a | 70% | 70% |
| Median / p95 latency | n/a | 3.9 s / 4.6 s | 3.9 s / 4.6 s |

**Neither target is met, and the reranker did not help.** The reranker itself works (relevant passage 0.98, irrelevant 0.00002, in English and Vietnamese; `wm-engine-llama --test rerank`). My reading, not yet confirmed: SQuAD 2.0's unanswerable questions are written to look answerable (the right topic, a plausible-but-wrong detail), so the passage is relevant and the model's sentence is "supported" by it, even though it answers a different question. Relevance and verification scores can't catch that; only the model saying NOT_FOUND can, and a 4B model says it too rarely.

What to try next, in order: (1) look at the failing cases by hand, which `wm-eval` doesn't print yet; (2) a larger answer model (Qwen3 14B or 32B; this machine can run both); (3) a stricter prompt or a second "does this passage answer this exact question" check; (4) bigger samples before trusting any change. The spec's targets were set for Qwen3 14B, so the 4B result is not yet a verdict on the design.

## Second round: the metric split, and Qwen3 14B (30 Nov 2026, same 60 questions plus 30 off-corpus)

The first round mixed two different things. SQuAD 2.0's "unanswerable" questions are adversarial rewrites of answerable ones ("Who invaded Scotland in the 10th century?" over a page about the Normans): the topic is present, one detail is false. That is not the product's promise ("not in your documents"), so `wm-eval` now reports it separately from **off-corpus** questions, taken from articles that were not indexed at all.

| | Target | Qwen3 4B | Qwen3 14B |
| --- | --- | --- | --- |
| Not-found, topic absent (NFR-QUAL-02) | 90% | **100%** of 30 | **100%** of 30 |
| Citation precision (NFR-QUAL-01) | 95% | 90.0% of 20 | **96.4%** of 28 |
| Answerable questions answered | n/a | 66.7% | 93.3% |
| Answer contains a gold answer | n/a | 50% | 90% |
| Not-found, adversarial false premise | none set | 50% | 36.7% |
| Median / p95 time to a finished answer | n/a | 4.0 s / 4.6 s | 13.7 s / 15.8 s |

What this says, with a 90-question sample and one seed (indicative, not a verdict):

- **The core promise holds on both models:** when the documents don't cover the topic, nothing is invented (60 of 60).
- **14B meets the citation target and answers far more of what is answerable**; 4B is too timid and too loose.
- **False-premise questions are the open weakness**, and the bigger model is slightly worse at them: it answers helpfully instead of noticing the premise is wrong. The reranker and the verifier cannot catch this because the cited passage really is about the topic. Ideas, untested: a prompt line telling the model to check names, dates and numbers in the question against the passages before answering; a second pass asking "does the passage state exactly what the question assumes?".
- **Latency:** 13.7 s to a finished answer on 14B on an M4 Pro, in a debug-friendly path with no streaming. NFR-PERF-02 is about the first token (2.5 s); that can't be measured until streaming exists. Prompt processing of eight passages is probably most of it.
- The reranker made no measurable difference in round one; it stays optional and off unless its model is installed.

## Third round: the reranker was never in the eval, and the CV report (1 Dec 2026)

**Correction.** `wm-eval --rerank` only echoed the flag into the results file; it never installed the reranker. Every number above (4B, 14B, and the first 8B run) was measured **without** the reranker, while the app always runs with it. The harness is fixed (`--rerank` now registers `bge-reranker-v2-m3`). "The reranker made no measurable difference in round one" was therefore not a measurement of the reranker.

**What the real pipeline does.** With the reranker on and the filter disabled (Qwen3 8B, same 90 questions, seed 1), the reranker's top score per question was:

| | answerable | adversarial | absent topic |
| --- | --- | --- | --- |
| lowest | 0.083 | 0.014 | 0.000 |
| median | 0.911 | 0.828 | 0.002 |
| highest | 0.996 | 0.992 | 0.075 |

Absent-topic questions were answered "not found" 30 of 30 even with the filter off, so the pre-filter is a cheap shortcut, not the safety net. The old cutoff of 0.15 threw away good matches whenever a question scores low against its documents. A user's collection of 140 CVs answered "not found" to every "who has skill X" question: the reranker scores those under 0.1, and the verifier scored a bare candidate name against passage text that never contains it (the name is in the file name).

**Fixes:** filter 0.15 to 0.02; a sentence the plain check rejects is re-checked against the file label plus the text (it can only rescue, never reject); list questions ("which", "who", "list") get one match per line and up to 12 passages; Markdown passages keep their structure; sentence spans no longer split at dots inside numbers. Regression test: `cv_collections_answer_who_has_a_skill_and_name_the_candidate` (real models, CV-style files).

**First measurement of the real pipeline** (Qwen3 8B + reranker, filter 0.02, 90 questions, seed 1, `eval/results/qwen3-8b-rerank.json`):

| | Target | Result |
| --- | --- | --- |
| Not-found, topic absent (NFR-QUAL-02) | 90% | **100%** of 30 |
| Citation precision (NFR-QUAL-01) | 95% | 89.7% of 29 |
| Answerable questions answered | n/a | 93.3% |
| Answer contains a gold answer | n/a | 83.3% |
| Not-found, adversarial false premise | none set | 40% |
| Median / p95 time to a finished answer | n/a | 5.2 s / 13.0 s |

Citation precision is still below 95% (one seed, 29 citations: indicative only). The false-premise weakness is unchanged in kind.
