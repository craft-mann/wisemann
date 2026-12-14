//! The document-set evaluation: the questions in `eval/questions/*.jsonl` asked over the public corpus
//! fetched by `eval/fetch-corpus.py` (contracts, an employee handbook, Vietnam's Labour Code).
//!
//! Three kinds of question, because they fail in different ways:
//! - `answerable`: must be answered, and every citation should point into a gold passage of the right file.
//! - `off_topic`: nothing in the corpus; must come back "not found".
//! - `false_premise`: right topic, wrong or missing detail; must come back "not found" (or a correction that
//!   cites the passage; today only "not found" counts as correct, and the other outcome is listed).
//!
//! Every miss is written to the results file with the question, the answer and what it cited, so failures
//! can be read and sorted by hand.

use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

use serde::Deserialize;
use serde_json::json;
use wm_core::Backend;
use wm_types::{AskFilter, SourceCard};

use crate::{norm, open_daemon, wait_idle, Args};

#[derive(Deserialize, Clone)]
struct Ref {
    file: String,
    quote: String,
}

#[derive(Deserialize, Clone)]
struct Q {
    id: String,
    lang: String,
    kind: String,
    question: String,
    #[serde(default)]
    gold: Vec<Ref>,
    #[serde(default)]
    answer: String,
    #[serde(default)]
    nearest: Vec<Ref>,
}

/// The same split rule as `eval/check-questions.py`: a third of the ids, chosen by hash, are held out.
/// (SHA-256 mod 3 of the id; computed here by calling the script's rule through a tiny local hash.)
fn split_of(id: &str) -> &'static str {
    // 256-bit hash mod 3 == (sum of 32-bit big-endian limbs weighted by 2^32 mod 3) mod 3; 2^32 mod 3 == 1,
    // so the value mod 3 is the sum of the eight 32-bit words mod 3.
    let h = sha256(id.as_bytes());
    let mut sum = 0u64;
    for w in h.chunks(4) {
        sum += u64::from(u32::from_be_bytes([w[0], w[1], w[2], w[3]]));
    }
    if sum.is_multiple_of(3) {
        "held"
    } else {
        "dev"
    }
}

/// Minimal SHA-256 (the harness has no hashing crate and this keeps the split identical to the Python check).
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

/// Word 4-grams of a text, normalised; short texts fall back to single words.
fn grams(s: &str) -> HashSet<String> {
    let words: Vec<String> = norm(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    if words.len() < 4 {
        return words.into_iter().collect();
    }
    words.windows(4).map(|w| w.join(" ")).collect()
}

/// A citation supports a question when it is in a gold file and its passage holds most of a gold quote
/// (a quote can straddle two passages, so "most", not "all").
fn supports(c: &SourceCard, gold: &[Ref]) -> bool {
    let passage = grams(&c.text);
    gold.iter().any(|g| {
        if c.file_name != g.file {
            return false;
        }
        let q = grams(&g.quote);
        !q.is_empty() && q.intersection(&passage).count() as f64 / q.len() as f64 >= 0.5
    })
}

#[derive(Default)]
struct Tally {
    n: usize,
    answered: usize,
    not_found: usize,
    citations: usize,
    supported: usize,
    right_file: usize,
    /// False-premise questions that were answered with a citation into the nearest passage: possibly a
    /// correction ("no, it is 6%"), possibly a wrong answer; an upper bound until read by hand.
    cited_nearest: usize,
}

pub(crate) async fn run(a: &Args) {
    let mut qs: Vec<Q> = vec![];
    let mut files: Vec<_> = std::fs::read_dir(&a.questions)
        .unwrap_or_else(|e| {
            eprintln!("{}: {e}", a.questions.display());
            std::process::exit(2)
        })
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    files.sort();
    for f in files {
        for line in std::fs::read_to_string(&f).unwrap().lines() {
            if !line.trim().is_empty() {
                qs.push(
                    serde_json::from_str(line).unwrap_or_else(|e| panic!("{}: {e}", f.display())),
                );
            }
        }
    }
    qs.retain(|q| {
        (a.split == "all" || split_of(&q.id) == a.split) && (a.lang == "all" || q.lang == a.lang)
    });
    if !a.only.is_empty() {
        qs.retain(|q| a.only.contains(&q.id));
    }
    if qs.is_empty() {
        eprintln!("no questions selected (split {}, lang {})", a.split, a.lang);
        std::process::exit(2);
    }
    if !a.corpus.is_dir() {
        eprintln!("{}: missing; run eval/fetch-corpus.py", a.corpus.display());
        std::process::exit(2);
    }

    let work = tempfile::tempdir().expect("temp dir");
    let data = work.path().join("data");
    let d = open_daemon(a, &data).await;
    d.collection_create("eval").await.unwrap();
    d.source_add("eval", a.corpus.to_str().unwrap(), true)
        .await
        .unwrap();
    let t = Instant::now();
    wait_idle(&d).await;
    eprintln!(
        "indexed the corpus in {:.1}s; {} questions (split {}, lang {})",
        t.elapsed().as_secs_f32(),
        qs.len(),
        a.split,
        a.lang
    );

    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let mut misses = vec![];
    let mut lat = vec![];
    // Seconds spent in each stage, per question: retrieve and rerank, read the passages, write the draft, verify and check.
    let mut stages: Vec<[f64; 4]> = vec![];
    for (i, q) in qs.iter().enumerate() {
        let t = Instant::now();
        // Watch the run: the passages the model was shown and its raw draft before verification, so a miss
        // can be put down to retrieval, generation or verification.
        let draft = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let ids = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let ranked = std::sync::Arc::new(std::sync::Mutex::new((
            Vec::<String>::new(),
            Vec::<f64>::new(),
        )));
        // When each stage began, in seconds since the question was asked: ranked, first piece, verifying.
        let marks = std::sync::Arc::new(std::sync::Mutex::new([f64::NAN; 3]));
        let hooks = wm_daemon::AskHooks {
            on_piece: Some({
                let draft = draft.clone();
                let marks = marks.clone();
                std::sync::Arc::new(move |p: &str| {
                    let mut m = marks.lock().unwrap();
                    if m[1].is_nan() {
                        m[1] = t.elapsed().as_secs_f64();
                    }
                    drop(m);
                    draft.lock().unwrap().push_str(p);
                })
            }),
            on_phase: Some({
                let ids = ids.clone();
                let ranked = ranked.clone();
                let marks = marks.clone();
                std::sync::Arc::new(move |name: &'static str, v: serde_json::Value| {
                    match name {
                        "ranked" => marks.lock().unwrap()[0] = t.elapsed().as_secs_f64(),
                        "verifying" => marks.lock().unwrap()[2] = t.elapsed().as_secs_f64(),
                        _ => {}
                    }
                    if name == "ranked" {
                        let strs = |k: &str| -> Vec<String> {
                            v[k].as_array()
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|x| x.as_str().map(str::to_owned))
                                        .collect()
                                })
                                .unwrap_or_default()
                        };
                        let nums: Vec<f64> = v["scores"]
                            .as_array()
                            .map(|a| a.iter().filter_map(serde_json::Value::as_f64).collect())
                            .unwrap_or_default();
                        *ranked.lock().unwrap() = (strs("ids"), nums);
                    }
                    if name == "reading" {
                        if let Some(a) = v["passage_ids"].as_array() {
                            *ids.lock().unwrap() = a
                                .iter()
                                .filter_map(|x| x.as_str().map(str::to_owned))
                                .collect();
                        }
                    }
                })
            }),
            cancel: None,
        };
        let r = d
            .ask_with(
                "eval",
                &q.question,
                None,
                Some(&a.answer_model),
                &AskFilter::default(),
                hooks,
            )
            .await;
        lat.push(t.elapsed().as_secs_f64());
        {
            let m = *marks.lock().unwrap();
            let end = t.elapsed().as_secs_f64();
            // A stage that did not happen (nothing retrieved, no draft) counts as zero.
            if !m[0].is_nan() && !m[1].is_nan() && !m[2].is_nan() {
                stages.push([m[0], m[1] - m[0], m[2] - m[1], end - m[2]]);
            }
        }
        let shown: Vec<String> = {
            let ids = ids.lock().unwrap().clone();
            d.store()
                .passage_refs(&ids)
                .await
                .map(|v| v.into_iter().map(|p| p.text).collect())
                .unwrap_or_default()
        };
        // Was every gold passage among the passages the model was given?
        let gold_shown = !q.gold.is_empty()
            && q.gold.iter().all(|g| {
                let quote = grams(&g.quote);
                !quote.is_empty()
                    && shown.iter().any(|t| {
                        quote.intersection(&grams(t)).count() as f64 / quote.len() as f64 >= 0.5
                    })
            });
        // Where did the first gold passage rank among the candidates, and with what reranker score?
        let (rank_ids, rank_scores) = ranked.lock().unwrap().clone();
        let cand: Vec<(String, String)> = d
            .store()
            .passage_refs(&rank_ids)
            .await
            .map(|v| v.into_iter().map(|p| (p.id, p.text)).collect())
            .unwrap_or_default();
        let gold_rank = q.gold.first().and_then(|g| {
            let quote = grams(&g.quote);
            rank_ids.iter().position(|id| {
                cand.iter().find(|(i, _)| i == id).is_some_and(|(_, t)| {
                    !quote.is_empty()
                        && quote.intersection(&grams(t)).count() as f64 / quote.len() as f64 >= 0.5
                })
            })
        });
        let draft = draft.lock().unwrap().clone();
        let Ok(mut r) = r else {
            eprintln!("error on {}: {:?}", q.id, r.err());
            continue;
        };
        // Citations are counted per cited passage, as before 0.2.4 (when two numbers can stand for two places in
        // one passage), so the measured numbers stay comparable.
        let mut seen = std::collections::HashSet::new();
        r.citations.retain(|c| seen.insert(c.passage_id.clone()));
        let answered = r.status == "complete";
        let supported = r.citations.iter().filter(|c| supports(c, &q.gold)).count();
        let right_file = r
            .citations
            .iter()
            .filter(|c| q.gold.iter().any(|g| g.file == c.file_name))
            .count();
        for key in [format!("{}/{}", q.kind, q.lang), format!("{}/all", q.kind)] {
            let tl = tallies.entry(key).or_default();
            tl.n += 1;
            tl.answered += usize::from(answered);
            tl.not_found += usize::from(!answered);
            tl.citations += r.citations.len();
            tl.supported += supported;
            tl.right_file += right_file;
            tl.cited_nearest += usize::from(
                q.kind == "false_premise"
                    && answered
                    && r.citations.iter().any(|c| supports(c, &q.nearest)),
            );
        }
        let why = match (q.kind.as_str(), answered) {
            ("answerable", false) => Some("not_found_but_answerable"),
            ("answerable", true) if r.citations.len() > supported => Some("unsupported_citation"),
            ("answerable", true) if supported == 0 => Some("no_citation_into_gold"),
            ("off_topic", true) => Some("answered_off_topic"),
            ("false_premise", true) => Some("answered_false_premise"),
            _ => None,
        };
        if let Some(why) = why {
            if a.verbose {
                eprintln!(
                    "MISS {} [{why}] {}\n   answer={:?}",
                    q.id, q.question, r.text
                );
            }
            misses.push(json!({
                "id": q.id, "kind": q.kind, "lang": q.lang, "why": why, "question": q.question,
                "expected": q.answer,
                "status": r.status, "answer": r.text, "removed_sentences": r.removed_sentences,
                "gold_in_shown_passages": gold_shown,
                "gold_rank_after_rerank": gold_rank,
                "gold_rerank_score": gold_rank.and_then(|i| rank_scores.get(i)),
                "top_rerank_score": rank_scores.first(),
                "candidates": rank_ids.len(), "passages_shown": shown.len(), "draft": draft,
                "nearest": q.nearest.iter().map(|g| json!({"file": g.file, "quote": g.quote})).collect::<Vec<_>>(),
                "gold": q.gold.iter().map(|g| json!({"file": g.file, "quote": g.quote})).collect::<Vec<_>>(),
                "cited": r.citations.iter().map(|c| json!({
                    "file": c.file_name, "supports": supports(c, &q.gold), "passage": c.text,
                })).collect::<Vec<_>>(),
            }));
        }
        if (i + 1) % 10 == 0 {
            eprintln!("{}/{} asked, {} misses", i + 1, qs.len(), misses.len());
        }
    }

    let stage_median: Vec<f64> = (0..4)
        .map(|k| {
            let mut v: Vec<f64> = stages.iter().map(|s| s[k]).collect();
            v.sort_by(f64::total_cmp);
            v.get(v.len() / 2).copied().unwrap_or(0.0)
        })
        .collect();
    eprintln!(
        "median seconds per stage: retrieve+rerank {:.2}, read passages {:.2}, write draft {:.2}, verify+check {:.2}",
        stage_median[0], stage_median[1], stage_median[2], stage_median[3]
    );
    lat.sort_by(f64::total_cmp);
    let p = |x: f64| {
        lat.get(((lat.len() as f64 * x) as usize).min(lat.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0)
    };
    let pct = |n: usize, of: usize| {
        if of == 0 {
            f64::NAN
        } else {
            100.0 * n as f64 / of as f64
        }
    };
    let mut summary = serde_json::Map::new();
    for (k, t) in &tallies {
        let v = if k.starts_with("answerable") {
            json!({
                "questions": t.n,
                "answered_pct": pct(t.answered, t.n),
                "citations": t.citations,
                "citation_precision_pct": pct(t.supported, t.citations),
                "citations_in_gold_file_pct": pct(t.right_file, t.citations),
            })
        } else {
            json!({
                "questions": t.n,
                "not_found_pct": pct(t.not_found, t.n),
                "answered_citing_nearest_passage": t.cited_nearest,
                "not_found_or_cited_correction_upper_bound_pct": pct(t.not_found + t.cited_nearest, t.n),
            })
        };
        summary.insert(k.clone(), v);
    }
    let report = json!({
        "dataset": "document set", "split": a.split, "lang": a.lang, "answer_model": a.answer_model,
        "rerank": a.rerank, "questions": qs.len(), "results": summary,
        "latency_s": { "median": p(0.5), "p95": p(0.95) },
        "stage_median_s": stage_median,
        "misses": misses,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "results": report["results"], "latency_s": report["latency_s"], "misses": misses.len(),
        }))
        .unwrap()
    );
    if let Some(out) = &a.out {
        if let Some(dir) = out.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(out, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
        eprintln!("wrote {} ({} misses)", out.display(), misses.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_split_matches_the_python_check() {
        // eval/check-questions.py: int(sha256(id), 16) % 3 == 0 means held out. Values computed with it.
        for (id, want) in [
            ("hb-001", "dev"),
            ("hb-002", "dev"),
            ("hb-003", "dev"),
            ("vi-001", "held"),
            ("ct-001", "dev"),
            ("ct-002", "held"),
        ] {
            assert_eq!(split_of(id), want, "{id}");
        }
        assert_eq!(
            sha256(b"abc")[..4],
            [0xba, 0x78, 0x16, 0xbf],
            "sha256 of 'abc' starts ba7816bf"
        );
    }

    #[test]
    fn a_citation_that_holds_most_of_the_gold_quote_in_the_right_file_supports_it() {
        let card = |file: &str, text: &str| SourceCard {
            n: 1,
            passage_id: "p".into(),
            path: file.into(),
            file_name: file.into(),
            page: None,
            section: None,
            text: text.into(),
            span_start: 0,
            span_end: 0,
            verified: true,
            file_changed: false,
            recognised: false,
        };
        let gold = vec![Ref {
            file: "a.md".into(),
            quote: "Employees receive twelve days of paid leave each year".into(),
        }];
        assert!(supports(
            &card(
                "a.md",
                "Employees receive twelve days of paid leave each year, rounded up."
            ),
            &gold
        ));
        assert!(!supports(
            &card(
                "b.md",
                "Employees receive twelve days of paid leave each year"
            ),
            &gold
        ));
        assert!(!supports(
            &card("a.md", "Parking is free on Fridays."),
            &gold
        ));
    }
}
