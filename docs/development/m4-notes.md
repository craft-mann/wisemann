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
| LanceDB for vectors and full-text | Vectors as blobs in SQLite, brute-force dot product; full-text with SQLite FTS5 (unicode61, diacritics removed so "nghi phep" finds "nghỉ phép") | One database, no extra dependency, no second index to keep consistent. 100,000 passages × 1,024 dimensions is about 100 M multiply-adds per query, inside NFR-PERF-03's 400 ms. **Not measured yet**; if it misses, LanceDB comes back behind the same `wm-retrieve` functions. |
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
