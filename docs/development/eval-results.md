# Evaluation results

How to run: `python3 eval/fetch-corpus.py && python3 eval/check-questions.py`, then
`cargo run --release -p wm-eval -- --set --split dev --model qwen3-8b-q4_k_m --rerank --verbose --out eval/results/NAME.json`
(models in `~/.wisemann-dev/models`). The set is 150 questions over 20 public documents (`eval/corpus.json`,
`eval/questions/`): 100 answerable, 20 false-premise, 30 off-topic; 30 in Vietnamese. Each question's split
(`dev` or `held`, a third held out) comes from a hash of its id. **Experiments use `dev` only; `held` is run once per
release.** Every miss is in the results file with the question, answer, citations and gold passage.

A citation counts as supported when it is in a gold file and its passage holds at least half of a gold quote's word
4-grams. That is strict: a right answer whose citation is the neighbouring passage counts as unsupported.

## 0.1.0 baseline (2 Dec 2026): Qwen3 8B, reranker on, `dev` split (90 questions)

| | Result | Target |
| --- | --- | --- |
| Citation precision, answerable questions | **83.6%** (46 of 55 citations) | 95% |
| ...English / Vietnamese | 82.2% / 90.0% | |
| Citations in the right file | 100% | |
| Answerable questions answered | 85.7% (54 of 63) | |
| Off-topic questions: "not found" | **100%** (15 of 15) | 90% |
| False-premise questions: "not found" | **50%** (6 of 12) | 90% |
| Latency | median 6.5 s, p95 12.4 s | |

24 misses: 9 unsupported citations, 9 "not found" on answerable questions, 6 answered false premises.

First reading of the 9 unsupported citations (not yet audited line by line): about half are right answers whose
citation is the next or previous passage (the sentence sits across a chunk boundary: ct-005, ct-008, hb-024), so part
of the gap is chunking, not the model. The rest are wrong or garbled claims (ct-015 gave a six-year ceiling where the
text says 24 months; ct-024 returned "Monthly Compensation of One-Time Payment"). The 9 answerable-but-not-found cases and the 6 answered false premises
have not been categorised yet. That is the next step.

Small sample: 12 false-premise and 63 answerable questions; one question moves a figure by 1.6 to 8 points. Read
changes of a few points as noise.

## Where the 0.1.0 misses come from (diagnostics added 2 Dec 2026)

`wm-eval --set` now records, for every miss, the passages the model was shown and its raw draft before
verification. Baseline `dev` split, 24 misses:

| Miss | Count | Cause |
| --- | --- | --- |
| "Not found" on an answerable question | 9 | 5 were correct answers removed by the verifier because they were fragments ("$75 [1].", "No [1]."); 4 were retrieval misses (the gold passage was never shown; `hb-006` was shown no passage at all) |
| Unsupported citation | 9 | 6 had the gold passage among those shown (wrong passage cited, or the sentence sits across a chunk boundary); 3 were retrieval misses |
| False premise answered | 6 | At least 3 are correct corrections that cite the right passage ("no, the match is up to 6%"), which the strict rule counts as a miss; see below |

False-premise scoring: the harness now also reports how many answered false-premise questions cite a nearest
passage. That is an **upper bound** on handled premises (5 of 12 answered ones cite it, so up to 11 of 12 handled),
because some of those are right corrections and some are wrong answers. Until read by hand, quote the strict number
(50%) and treat the rest as a range.

`ct-046` was written as a false premise but "No, the letter leaves the NDA in force" is a correct, cited answer, so it
was reclassified as answerable (the question file changed on 2 Dec 2026, after the baseline; the baseline file still
lists it as false-premise).

## Experiments (dev split, Qwen3 8B, reranker on; one change each; keep only what the numbers support)

| # | Change | Answered | Citation precision | False premise "not found" | Verdict |
| --- | --- | --- | --- | --- | --- |
| 0 | 0.1.0 baseline | 85.7% | 83.6% | 50.0% | |
| 1 | Prompt asks for complete sentences that restate the question | 87.3% | 82.1% | 33.3% | **Rejected**: restating the question's premise makes the model accept false ones; 3 questions regressed to "not found" |
| 2 | Verifier scores a fragment ("$75 [1].") with its question, and every figure in it must be in the cited passage | 92.2% | 81.7% | 45.5% | **Kept**: recovers 3 answers (`hb-019`, `hb-027`, `vi-012`); costs one citation of precision, within noise. Known weakness: a bare "Yes" or "No" has no figure to check, so it passes if the cited passage is relevant |

Experiment 2 also found that the figures check must skip passages that write numbers as words ("twenty-five days")
(four real-model tests in `wm-daemon` failed until it did).
| 3 | Reranker keep cutoff 0.02 to 0.005; show 10 passages instead of 8 | 93.8% | 85.0% | 54.5% | **Kept**: fixes `ct-014` (gold passage was 9th), `hb-006` (gold ranked first but scored 0.0117, so it was dropped and the model saw nothing), and two more; off-topic stays 15 of 15 "not found". Cost: median latency 6.9 s to 9.8 s (p95 13.0 to 14.1 s), more text for the model to read |

Retrieval misses left after experiment 3 (gold passage ranked 24th to 31st of 40 with a reranker score under 0.05:
`ct-005`, `ct-015`, `ct-024`, `ct-056`, `ct-074`): the question names parties ("Fortrea", "Labcorp") while the
contract calls them "Service Recipient" and "Service Provider", and a reranker reading one passage cannot know that.
Needs the document's definitions near the passage; not tried yet.
| 4 | Re-point a sentence to the shown passage that supports it better, even when the named one passes | 96.9% | 81.5% | 54.5% | **Rejected**: the sentence-vs-passage scorer is too loose to rank passing passages; it re-pointed correct citations to unrelated text (a privacy-law passage, a sabbatical policy) |
| 4b | Same, but only when the passage the model named fails the check (rescue a right answer instead of dropping it) | 96.9% | 84.1% | 54.5% | **Kept**: rescues `ct-041` and `vi-013`; one new questionable citation (`vi-020`, an English passage for a Vietnamese answer). Median latency is now 10.7 s (baseline 6.3 s): the 10 passages and extra scoring cost time, to be watched |
| 5 | After verification, ask the model "does the passage state every fact in this answer, and does it respond to what was asked (not to what the question wrongly assumes)?"; remove the answer on a clear NO | 84.4% | 87.3% | 90.9% | Variant, see 5b: too eager; also removed correct corrections ("no, the match is up to 6%") |
| 5b | Same check, only "is every fact in the answer stated in the passages?" | 84.4% | **89.1%** | **90.9%** | **Kept**: clears the false-premise target on this split. Costs 8 answers (answered 96.9% to 84.4%); reading the removed drafts, about half were wrong or garbled (`ct-014` "six months", `ct-024` "One-Time Payment", `ct-016`, `vi-008` missing "unpaid") and about half were right (`ct-071`, `vi-018`, arguably `hb-015`). A silent "not found" is the intended outcome for the first kind. Extra cost: one short generation per answer (median latency 10.7 s to 11.5 s) |
| 6 | Show 6 passages to the answer model instead of 10 (`TOP` 10 to 6), everything else as 5b | 85.9% | 89.3% | 81.8% | **Kept**: median latency 11.5 s to 9.3 s, p95 17.3 s to 14.2 s; answered and precision unchanged. The false-premise drop is one question of 11 (`ct-001`), within noise. Still above the 0.1.0 median of 6.5 s: the final check and reranking the 40 candidates are the remaining cost |
| 7 | Skip the final check when the weakest cited sentence scores 0.7 or more against its passage | 92.2% | 86.7% | 54.5% | **Rejected**: median latency 9.3 s to 7.8 s, but false premises refused fell 81.8% to 54.5% and precision 89.3% to 86.7% (new misses `ct-039`, `ct-053`, `vi-026`, all false premises). The reranker scores a false-premise answer high because it cites the nearest passage in plausible wording, so the score cannot say which answers need the check |
| 8 | 6 passages, final check switched off (`FINAL_CHECK` constant) | 93.8% | 86.9% | 45.5% | Measured, not chosen: against 0.1.0 on dev it answers more (85.7% to 93.8%) and is more precise (83.6% to 86.9%) at median 7.9 s (0.1.0: 6.3 s), but false premises are no better (50.0% to 45.5%). With the check (row 6) false premises reach 81.8% and precision 89.3%, answered 85.9% (equal to 0.1.0 on dev), median 9.3 s. The check is the false-premise feature; whether it is default or an option is the owner's decision |
| 9 | Fragment rule widened: sentences under 8 words (was 4) are scored with their question, as exp 6 | 85.9% | 89.3% | 81.8% | **Rejected**: no effect, the same 17 questions miss. The short correct answers that become "not found" (`ct-016`, `vi-008`, `vi-018`) are not removed by the fragment rule; the cause is elsewhere (the final check or the threshold) and is not chased in 0.2 |
| 10 | Citation moves to the reranker's top passage when the cited one scores 0.4 or more below it on the question, the top one scores 0.5 or more and also supports the sentence (`RANK_GAP`, `RANK_TOP_MIN`) | 85.9% | 91.1% | 81.8% | **Kept, small**: precision 89.3% to 91.1% (one citation: `ct-049` fixed), `vi-008` now answered and correct, `ct-022` newly "not found" (its draft cited passage [8], so it looks like generation noise, not the rule). Three look-alike cases it was meant for (`ct-046`, `ct-060`, `hb-024`) are unchanged: their cited passage is probably also ranked high, and loosening the gap is the direction experiment 4 rejected. Median latency 9.6 s to 10.5 s, within the spread between runs. Within noise on dev; held-out is untested |
| 11 | Answer prompt gains one sentence: passages can look alike, cite the one that itself states the fact, not one that only mentions the same words or figure (on top of 10) | 85.9% | 92.7% | 81.8% | **Kept**: precision 91.1% to 92.7% (51 of 55), Vietnamese 12 of 12 answered with 100% precision (was 11 of 12); `ct-022`, `ct-060`, `hb-015` now right. Three answers that were right in 10 are now "not found" (`ct-028`, `ct-041`, `ct-059`), so answered is unchanged at 55 of 64. Net gain is about one question, within noise; kept because it is language-neutral and points the same way as 10. Median 9.5 s. Held-out untested |
| 12 | The reranker reads the file name with each passage (`label` + text), as the answer model already does | 92.2% | **95.1%** (58 of 61) | **90.9%** | **Kept**: the defined-term misses now rank: `ct-015` 25th to answered right, `ct-074` 24th to right, `ct-005` 29th to 7th, `ct-056` 31st to 15th; false premises refused 81.8% to 90.9% (`ct-001` now refused); answered 55 to 59 of 64, Vietnamese stays 12 of 12. Cost: median latency 9.5 s to 11.0 s (longer reranker inputs). First run to meet the 95% precision and 90% false-premise targets on dev; held-out untested, and a one-change gain this size on 64 questions needs the held run to be believed |
| 13 | 0.2.2 latency: show the model 4 passages instead of 6 (`TOP` 6 to 4) | not run | — | 81.8% (was 90.9%) | **Reverted**. Median 8.6 s to 7.5 s (reading the passages 5.0 s to 3.4 s), but answered 92.2% to 89.1% (Vietnamese 100% to 91.7%) and false premises 90.9% to 81.8%. A larger batch for reading the prompt (`n_ubatch` 2048) changed nothing (4.53 s to 4.59 s): reading is compute-bound, about 2.4 ms per prompt token. |
| 14 | 0.2.2: one prompt line for every question: "if the question asks whether anyone or anything matches, name each match..." (found with a user's Candidates collection: "Any candidates strong python?" got "Yes, there are candidates with strong Python skills. [1]", which the source check rightly removed) | 95.1% (was 95.1%) | 93.1% | 90.9% | **Reverted**. Answered 92.2% to 85.9% (English 90.4% to 84.6%, Vietnamese 100% to 91.7%), precision 95.1% to 93.1%, median latency 8.6 s to 11.1 s; five questions that passed now fail (`ct-041`, `ct-048`, `ct-060`, `hb-014`, `vi-020`). The model starts listing for ordinary questions. Replaced by a narrow change: a question that opens with "Any" or "Are there" gets the existing one-match-per-line instruction and 12 passages. No dev or held question opens that way, so the eval numbers are unchanged by construction. |

Note on false-premise scoring: experiment 5b's 90.9% counts "not found" only. Right corrections that cite the passage
("no, it is 6%") are now also turned into "not found" by the check, so the product trades a useful correction for
silence. Whether to keep corrections is a product decision; if wanted, the check should exempt answers that cite the
nearest passage and contradict the question's number, which needs a way to detect "contradicts the premise".


## Held-out split, run once with the final setup (3 Dec 2026)

60 questions nobody tuned on: 37 answerable (29 English, 8 Vietnamese), 8 false-premise, 15 off-topic.

| | 0.1.0 pipeline | After experiments 2, 3, 4b, 5b | Target |
| --- | --- | --- | --- |
| Citation precision | 83.3% (30 of 36) | **87.1%** (27 of 31) | 95% |
| Answerable questions answered | 91.9% | 78.4% | not set |
| False-premise "not found" | 12.5% (1 of 8) | **62.5%** (5 of 8) | 90% |
| Off-topic "not found" | 100% (15 of 15) | 100% (15 of 15) | 90% |
| Latency, median / p95 | 6.5 s / 12.3 s | 12.1 s / 16.6 s | |

What this says, plainly:
- **The false-premise gain is real but smaller than the dev split showed** (90.9% there, 62.5% here, on 8 questions: one
  question is 12.5 points). The target is not met.
- **Citation precision rose about 4 points to 87.1%; the 95% target is not met.** English is 95.7% (22 of 23);
  Vietnamese is 62.5% (5 of 8) on very few citations.
- **Answered fell 13.5 points.** The final check turns doubtful answers into "not found". Right answers are lost with
  the wrong ones; this is the price of silence over error and is a product decision, not a settled improvement.
- **Latency nearly doubled** (median 6.5 s to 12.1 s): 10 passages instead of 8, extra scoring, and one more model
  call per answer. This is a real cost for the 2.5 s time-to-first-token target (NFR-PERF-02) and must be reduced
  (for example run the check only on answers the verifier scored near its threshold, or skip it when the first pass
  was clearly supported).
- Off-topic questions are answered "not found" every time on both splits.

Open for the next round, in the order I would take them: cut the latency; keep right corrections ("no, it is 6%") from
being turned into "not found"; defined terms in contracts ("Service Recipient" is "Fortrea") for the five retrieval
misses; Vietnamese citations; then re-run the held-out split once more.

## Held-out split, release candidate for 0.2.0 (4 Dec 2026)

The second and last held-out run: 6 passages shown, Careful mode on (the final check), everything else as the dev
experiments. Same 60 questions.

| | 0.1.0 pipeline | 0.2.0 candidate | Target |
| --- | --- | --- | --- |
| Citation precision | 83.3% (30 of 36) | **92.3%** (24 of 26) | 95% |
| Answerable questions answered | 91.9% | 67.6% (25 of 37) | not set |
| False-premise "not found" | 12.5% (1 of 8) | **62.5%** (5 of 8) | 90% |
| Off-topic "not found" | 100% | 100% (15 of 15) | 90% |
| Latency, median / p95 | 6.5 s / 12.3 s | 9.8 s / 12.6 s | |

What this says, plainly:
- **Precision up 9 points and false-premise detection up from 1 of 8 to 5 of 8; neither target is met.** Latency is
  3 s above 0.1.0 (it was 12.1 s before showing 6 passages instead of 10).
- **Answered fell to 67.6%, and Vietnamese is where it hurts: 3 of 8 answered (37.5%), against 75.9% in English.** In
  Vietnamese, six of the misses had the right passage ranked first and a correct draft (`vi-003`, `vi-006`, `vi-010`,
  `vi-014`, `vi-019`, and `vi-001` with a wrong citation); the answer was removed afterwards. The likely cause is the
  final check (Careful mode), which is a yes/no question to a model that is weaker in Vietnamese. Not proven: no
  Vietnamese run with the check off exists yet. Until it is looked at, Vietnamese users who find too many "not found"
  can switch Careful mode off (Settings, Privacy).
- English: 75.9% answered, 95.7% precision (22 of 23).
- Three of the English misses (`ct-002`, `ct-017`, `ct-026`) are contract questions whose passage ranks 7th to 18th,
  outside the 6 shown; the rest had the passage in view and were still answered "not found" or cited the wrong one.

## 0.2.1, step 1: is the final check what costs Vietnamese answers? (5 Dec 2026, dev split only)

The 12 answerable and 3 other Vietnamese questions of the dev split, `qwen3-8b-q4_k_m`, `--rerank`, 6 passages, with
the final check off (`wm-eval --no-check`) and on:

| Vietnamese, dev | Check off | Check on |
| --- | --- | --- |
| Answerable answered | 12 of 12 | 10 of 12 |
| Citation precision | 91.7% (11 of 12) | 100% (10 of 10) |
| False premises refused | 0 of 2 | 2 of 2 |
| Median latency | 8.1 s | 11.5 s |

- **The check is not what cost Vietnamese on dev.** It removed two answers (`vi-008`, `vi-018`) and refused both false
  premises, which the unchecked run answered (`vi-022`, `vi-026`). That is the same trade as in English.
- **`vi-008` was removed rightly or nearly so:** the draft says "01 ngày" and omits "không hưởng lương", which the
  question asks about, and cites passage [2]; the unchecked run's citation is marked unsupported.
- **The held-out result (3 of 8 answered) is not reproduced on dev.** Either the held Vietnamese questions are harder
  than dev, or the check is harsher on them; 8 questions cannot tell. No held-out Vietnamese run with the check off has
  been made for 0.2.1 (the held split is kept for the release candidate).

### Step 1, held-out Vietnamese diagnostic (5 Dec 2026)

Run once at the owner's request to finish step 1; the 8 held Vietnamese answerable questions were already seen in the
0.2.0 report. It is a diagnosis, not a tuning run: nothing was changed from it.

| Vietnamese, held | Check on (0.2.0) | Check off |
| --- | --- | --- |
| Answerable answered | 3 of 8 | 8 of 8 |
| Answers with a supported citation | 2 of 3 | 4 of 8 |
| False premises refused | 4 of 4 | 1 of 4 |
| Median latency | 9.8 s | 7.7 s |

- **The check is the stage that removes the answers, as suspected, but it removes mostly the wrong ones.** Of the five
  answers it removed, three (`vi-003`, `vi-010`, `vi-019`) are marked "unsupported citation" when the check is off, so
  they would have shown a wrong source; two (`vi-006`, `vi-014`) were right and are lost.
- **The underlying Vietnamese problem is citation accuracy, not the check:** without the check half of the Vietnamese
  answers cite the wrong passage (4 of 8), and three of four false premises get an answer.
- **So the 0.2.0 advice to turn Careful mode off for Vietnamese trades "not found" for wrong citations and answered
  false premises.** It is worth changing in the README, changelog and release notes.
- Step 1 conclusion: do not touch the check; improve Vietnamese citation choice (the verifier and the citation
  retarget), measured on dev. That is the new step 2.

## Held-out split, release candidate for 0.2.1 (7 Dec 2026)

Experiments 10, 11 and 12 together (citation follows the reranker's top passage; "cite the passage that itself states
the fact"; the reranker reads the file name). Run once. The Vietnamese held questions had been looked at before for the
check-off diagnostic (see above); nothing was tuned on them.

| | 0.1.0 pipeline | 0.2.0 | 0.2.1 candidate | Target |
| --- | --- | --- | --- | --- |
| Citation precision | 83.3% | 92.3% (24 of 26) | **90.6%** (29 of 32) | 95% |
| Answerable questions answered | 91.9% | 67.6% (25 of 37) | **83.8%** (31 of 37) | not set |
| ...English / Vietnamese | | 75.9% / 37.5% | 82.8% / **87.5%** | |
| False-premise "not found" | 12.5% | 62.5% (5 of 8) | **75.0%** (6 of 8) | 90% |
| Off-topic "not found" | 100% | 100% | 100% (15 of 15) | 90% |
| Latency, median / p95 | 6.5 s / 12.3 s | 9.8 s / 12.6 s | 9.8 s / 14.5 s | |

- **Answered rose 16 points, Vietnamese from 3 of 8 to 7 of 8.** The three contract questions that missed because their
  passage ranked 7th to 17th (`ct-002`, `ct-017`, `ct-026`) are answered now.
- **Precision is 1.7 points lower than 0.2.0, which is a miss of the plan's own bar ("not below 92.3%").** More answers
  means more chances for a wrong citation: 3 of 32 now (`ct-063`, `hb-029`, `vi-019`), 2 of 26 before. The count of
  wrong citations went from 2 to 3 while right ones went from 24 to 29. Not met: 95%.
- **False premises: 6 of 8 refused (`ct-045`, `hb-034` answered), up from 5 of 8; target 90% not met.** One question is
  12.5 points.
- **Latency is unchanged at 9.8 s median (p95 14.5 s)**, against 6.5 s for 0.1.0.
- Dev (64 questions) read 95.1% precision and 90.9% false premises for the same code; held is lower on both. Dev
  numbers were selected on; the held numbers are the ones to quote.

## 0.2.2: where the answer time goes (7 Dec 2026, dev split, Qwen3 8B, reranker on, Careful on)

Median seconds per stage, from `wm-eval` (new: `stage_median_s` in the results file): retrieve and rerank 2.0, read the passages 5.0, write the draft 0.6, verify and final check 1.8. Total median 8.6 s, p95 13.0 s. Reading six passages (about 1,900 tokens) is more than half of it and does not shrink with batch size. The remaining levers are fewer or shorter passages (experiment 13: costs answers) or a smaller model.

## 0.2.2: indexing speed (NFR-PERF-04), measured for the first time (7 Dec 2026, Apple M4 Pro, 48 GB)

`wm-eval --index-only --corpus DIR` indexes a folder with the real search model (BGE-M3 Q8) and reports pages per second and the highest memory seen. Test set: 40 generated text PDFs, 1,184 pages, 4,587 passages (about 3.9 passages per page; text from the dev corpus, shuffled per file, made with `cupsfilter`).

| Measure | Spec | Measured |
| --- | --- | --- |
| Indexing throughput | 30 pages/s reference, 10 pages/s floor | **5.8 pages/s** (22 passages/s), 204 s for 1,184 pages |
| Highest memory while indexing | not set | 1.36 GB (the search model and the index) |
| The 20 dev-corpus text files | | 423 passages in 26 s (16 passages/s, includes model load) |

Where the time goes: reading the files takes under a second; embedding takes all the rest, 1.4 s for each batch of 32 passages (about 7,000 tokens/s, near what this GPU does with a Q8 model of this size); saving the vectors and choosing the next batch take about 0.1 s in total. So it is compute-bound, not waiting on anything.

Tried and reverted: packing 8 passages into each GPU call. Vectors were identical (cosine above 0.9999 on 11 texts, short, long and Vietnamese), but throughput gained only 5% (204 s to 194 s) while peak memory doubled to 2.9 GB, because attention then covers the whole packed batch.

Not done: a half-precision BGE-M3 file (may run faster than Q8 on Metal, costs 1.1 GB of download and disk; needs a measurement before any recommendation). The spec numbers do not say which Mac or how many passages a page has; at 3.9 passages per page, 30 pages/s would need about 117 passages/s, five times what this chip does with this model. For the owner: either state the reference hardware and page size, or restate the target in passages per second. Not edited by me.

## 0.2.3: the scanned subset (A3), dev split

Ten invented one-page documents, five English and five Vietnamese, drawn and degraded like scans and phone photos (`tests/manual/ocr-spike/make-eval.sh`; files in `eval/scans-corpus`, their true text in `eval/scans-truth`, 26 questions in `eval/questions-scans`). Six PDFs are scanner-style (skew, noise, 75 dpi), four are phone photos (shadow, blur, JPEG). The text is ours, so it is published. Reported **separately** from the main table; the main corpus has no scans, so its numbers do not move.

**OCR error rate** (`wm-eval --ocr-cer eval/scans-corpus`, Vision as indexing calls it): English 0.6% mean (worst 2.9%), Vietnamese 0.3% mean (worst 1.1%). One finding on the way: pages were first drawn at 72 dpi in a blank bitmap (the PDF drawing call never enlarges a page); with that fixed, the two lowest-resolution PDFs went from 50 to 61% error to 0%. The test files are easy by design (clean type, one column); real scans are not measured.

**Questions** (17 on the dev split, Qwen3 8B, reranker, Careful mode, 1 run): 13 answerable, all 13 answered, 12 cited correctly (92%), all 13 cited the right file; 4 false-premise questions, all 4 "not found". Median 2.3 s per question (a 10-file collection).

The one miss: "How long should the pancake batter rest?" answered "15 minutes [1]", cited the right file, but the scan read "tor 15 minutes" and "z eggs", so the passage does not hold enough of the gold quote and the check counts the citation as unsupported. The answer is right; the label says "recognised from a scan". Counted as a miss, not corrected.

**Indexing cost**: the same ten documents as text files index in 0.5 s (20 pages/s); as scans, 1.4 s (7 pages/s), so recognition costs about 0.1 s a page on these small images (620 by 450 pixels up to about 1,700 by 2,300). A full A4 page at 200 dpi was not timed; scans are read after the text files of a folder.

Nine of 26 questions are on the held split and are not run until B3. With 17 questions, one question is 6 points: treat differences under 2 questions as noise.

## Held-out split, release candidate for 0.2.3 (10 Dec 2026)

Run once, after every 0.2.3 change was in (OCR, scanned subset, B1/B2 fixes). Qwen3 8B, reranker, Careful mode on, 1 run; the same setup as 0.2.1. Nothing was tuned on these questions. Files: `eval/results/set-0.2.3-held.json`, `set-0.2.3-scans-held.json` (and `.log`).

**Main set (60 questions, no scans).** Identical to 0.2.1, as expected: the main corpus has no scans.

| | 0.2.1 | 0.2.3 | Target |
| --- | --- | --- | --- |
| Citation precision | 90.6% (29 of 32) | **90.6%** (29 of 32) | 95%, not met |
| Answerable answered | 83.8% (31 of 37) | **83.8%** (31 of 37) | not set |
| ...English / Vietnamese | 82.8% / 87.5% | 82.8% / 87.5% | |
| False-premise "not found" | 75.0% (6 of 8) | **75.0%** (6 of 8) | 90%, not met |
| Off-topic "not found" | 100% (15 of 15) | **100%** (15 of 15) | 90% |
| Latency, median / p95 | 9.8 s / 14.5 s | 9.5 s / 14.0 s | |

Eleven misses, the same kind as before: 5 answerable questions came back "not found" (`ct-025`, `ct-030`, `ct-066`, `hb-016`, `hb-030`) plus `vi-014`; 3 wrong citations (`ct-063`, `hb-029`, `vi-019`); 2 false premises answered (`ct-045`, `hb-034`). OCR did not move the main numbers.

**Scanned subset (9 held questions, separate).**

| | Result |
| --- | --- |
| Answerable (7: 4 English, 3 Vietnamese) | 7 of 7 answered, 7 of 7 cited the right passage |
| False premise (2) | 0 of 2 "not found" |
| Median / p95 | 2.5 s / 2.9 s |

The two false-premise misses are `sc-006` and `sc-019` ("What time does the clinic open on Sunday?" in English and Vietnamese). The answer was "The clinic is closed on Sunday [1]", which is correct and cited to the right sentence. The question is badly designed: the document states the answer, so there is no false premise to refuse. Counted as misses, labels not changed after the run; the dev split had 4 of 4. With 9 questions, one question is 11 points. Not evidence about real scans: the files are invented, clean, one-column.

**Not measured:** the "Any" / "Are there" list opener (no held question opens that way), the 8 GB floor machine and macOS 14 (no device available).

## 0.2.4: dev split after one number per cited place (15 Dec 2026)

`wm-eval --set --split dev --model qwen3-8b-q4_k_m --rerank` (Careful on), run once to confirm that numbering each cited place (instead of each passage) did not change quality. The held split was not run for 0.2.4: the only answer-path change is how citations are numbered and highlighted, and the eval counts citations per cited passage as before.

| | 0.2.4 dev | 0.2.2 dev (row 12) |
| --- | --- | --- |
| Answerable answered | 92.2% (59 of 64) | 92.2% |
| Citation precision | 95.1% (58 of 61) | 95.1% |
| False premises refused | 90.9% (10 of 11) | 90.9% |
| Off-topic refused | 100% (15 of 15) | 100% |
| Vietnamese answerable | 12 of 12 answered, 100% precise | same |
| Median / p95 | 13.0 s / 20.6 s | 8.6 s / 13.0 s |

Quality is identical. Latency was higher on this run; it was not repeated (the Mac may still have been busy after the app build), so it is recorded, not explained.
