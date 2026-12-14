//! The ask pipeline: retrieve, generate from numbered passages, verify every sentence, persist.
//! "Cited or silent": nothing the model said reaches the user unless a passage supports it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use wm_answer::{Scorer, Status};
use wm_store::{CitationRow, PassageRef, Store};
use wm_types::{
    Answer, AppError, AppResult, AskFilter, ErrorCode, SourceCard, Thread, ThreadMessage,
};

use crate::engines::{Engines, SupportScorer, EMBED_MODEL};

/// Candidates taken from the fused search before the reranker picks the best few.
const CANDIDATES: usize = 40;
/// A passage must score at least this against the question to be shown to the model (spec 02). This is a
/// cheap pre-check, not the safety net: the verifier below still removes anything unsupported. Calibrated on
/// SQuAD 2.0 with `wm-eval --rerank` (Qwen3 8B): the lowest top score of an answerable question was 0.083
/// (CV questions like "who knows Python and machine learning" score under 0.1), absent-topic questions
/// scored a median of 0.002 and were still answered "not found" 30 of 30 with the filter off. The old
/// value of 0.15 threw away good matches, so whole collections of CVs answered "not found".
const RERANK_KEEP: f32 = 0.005;
/// A sentence must score at least this against the passage it cites when the reranker verifies it.
pub const RERANK_SUPPORT: f32 = 0.30;

/// Passages shown to the model; more for a question that asks for a list of matches ("which candidates...").
const TOP: usize = 6;
const TOP_LIST: usize = 12;
/// A sentence needs at least this support from a passage it cites (tuned on the fixture questions;
/// `docs/development/m4-notes.md`).
pub const SUPPORT_THRESHOLD: f32 = 0.5;
const MAX_NEW_TOKENS: usize = 400;

pub fn card(
    n: u32,
    p: &PassageRef,
    span: (u32, u32),
    verified: bool,
    stored_sha: Option<&str>,
) -> SourceCard {
    SourceCard {
        n,
        passage_id: p.id.clone(),
        path: p.path.clone(),
        file_name: std::path::Path::new(&p.path)
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or(&p.path)
            .to_owned(),
        page: p.page,
        section: p.section.clone(),
        text: p.text.clone(),
        span_start: span.0,
        span_end: span.1,
        verified,
        file_changed: stored_sha.is_some_and(|s| s != p.file_sha256),
        recognised: p.recognised,
    }
}

/// Receives each new piece of the draft.
pub type PieceFn = Arc<dyn Fn(&str) + Send + Sync>;
/// Told when a stage starts, with a little JSON about it: `warming` (the answer model is being loaded),
/// `searching` (`documents`), `reading` (`passages`, `documents`, up to four `files` names) and `verifying`.
/// Writing is not a stage of its own: it starts with the first piece.
pub type PhaseFn = Arc<dyn Fn(&'static str, serde_json::Value) + Send + Sync>;

/// What a caller can watch and do while an answer is being made (the desktop app streams it, FR-ASK-02).
/// `on_piece` receives each new piece of the model's draft as it is generated; `on_phase("verifying")`
/// fires when generation ends and the sources are being checked; setting `cancel` stops generation at the
/// next piece. The draft is a draft: nothing is an answer until every sentence has been checked.
#[derive(Clone, Default)]
pub struct Hooks {
    pub on_piece: Option<PieceFn>,
    pub on_phase: Option<PhaseFn>,
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Hooks {
    fn cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::SeqCst))
    }
}

/// What the user asked, and where.
pub struct Request<'a> {
    pub collection: &'a str,
    pub question: &'a str,
    pub thread: Option<&'a str>,
    pub model: Option<&'a str>,
    /// Only files matching this may be cited (FR-ASK-07).
    pub filter: &'a AskFilter,
}

/// Ask the model whether the finished answer is stated by the passages it cites (see
/// `wm_answer::build_check_messages`). True when the answer may stand.
async fn check_answer(
    generator: &std::sync::Arc<wm_engine_llama::Generator>,
    question: &str,
    verified: &wm_answer::Verified,
    passages: &[PassageRef],
) -> bool {
    // Each cited passage once, under the first number it has in the answer (two numbers can stand for two
    // places in one passage; the checker needs the passage only once).
    let mut cited: Vec<(usize, &PassageRef)> = vec![];
    for c in &verified.citations {
        if cited.iter().any(|(_, p)| p.id == c.passage_id) {
            continue;
        }
        if let Some(p) = passages.iter().find(|p| p.id == c.passage_id) {
            cited.push((c.n, p));
        }
    }
    if cited.is_empty() {
        return true;
    }
    let messages = wm_answer::build_check_messages(question, &verified.text, &cited);
    let g = generator.clone();
    let reply = tokio::task::spawn_blocking(move || {
        let m: Vec<(&str, &str)> = messages
            .iter()
            .map(|(r, c)| (r.as_str(), c.as_str()))
            .collect();
        g.generate(&m, 8, |_| true)
    })
    .await;
    match reply {
        Ok(Ok(r)) => wm_answer::check_passes(&r.text),
        _ => true,
    }
}

pub async fn ask(
    store: &Store,
    engines: &Arc<Engines>,
    ctx_for: impl Fn(&str) -> u32,
    req: Request<'_>,
    strict_default: bool,
    careful: bool,
    hooks: Hooks,
) -> AppResult<Answer> {
    let Request {
        collection,
        question,
        thread,
        model,
        filter,
    } = req;
    let started = Instant::now();
    let question = question.trim();
    if question.is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput, "question is empty"));
    }
    let coll = store.resolve_collection(collection).await?;
    let coll_row = store.collection(&coll).await.ok();
    let strict = coll_row
        .as_ref()
        .map_or(strict_default, |c| c.strict_citations);
    let documents = coll_row.as_ref().map_or(0, |c| c.stats.files);
    let phase = |name: &'static str, detail: serde_json::Value| {
        if let Some(f) = &hooks.on_phase {
            f(name, detail);
        }
    };
    let thread_id = match thread {
        Some(t) => {
            if store.thread_collection(t).await? != coll {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    "thread belongs to another collection",
                ));
            }
            t.to_owned()
        }
        None => store.create_thread(&coll, question).await?,
    };
    // Earlier turns for follow-ups (FR-ASK-08): complete answers only.
    let msgs = store.thread_messages(&thread_id).await?;
    let mut history = vec![];
    let mut last_q: Option<String> = None;
    for m in &msgs {
        match (m.role.as_str(), m.status.as_str()) {
            ("user", _) => last_q = Some(m.content.clone()),
            ("assistant", "complete") => {
                if let Some(q) = last_q.take() {
                    history.push((q, m.content.clone()));
                }
            }
            _ => {}
        }
    }
    store
        .add_message(&thread_id, "user", question, "complete", None, None)
        .await?;

    // 0. After a quiet spell the answer model is unloaded: load it first, saying so, instead of stalling later.
    if !engines.generator_loaded().await {
        phase("warming", serde_json::json!({}));
        let _ = engines.generator(model, &ctx_for).await; // a missing model is reported where it is needed
    }
    phase("searching", serde_json::json!({ "documents": documents }));

    // 1. Retrieve. A follow-up like "and the second one?" searches with the previous question too.
    let embedder = engines.embedder().await;
    let search_text = match history.last() {
        Some((q, _)) if question.split_whitespace().count() < 6 => format!("{q} {question}"),
        _ => question.to_owned(),
    };
    let qvec = match &embedder {
        Some(e) => {
            let (e, t) = (e.clone(), search_text.clone());
            tokio::task::spawn_blocking(move || e.embed(&[t]))
                .await
                .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?
                .ok()
                .and_then(|mut v| v.pop())
        }
        None => None,
    };
    let reranker = engines.reranker().await;
    let top = if wm_answer::wants_list(question) {
        TOP_LIST
    } else {
        TOP
    };
    let take = if reranker.is_some() { CANDIDATES } else { top };
    let hits = wm_retrieve::search(
        store,
        engines.index(),
        &coll,
        &search_text,
        qvec.as_deref(),
        EMBED_MODEL,
        take,
        filter,
    )
    .await?;
    let mut passages: Vec<PassageRef> = hits.into_iter().map(|h| h.passage).collect();
    // The reranker's score of each shown passage against the question (empty without a reranker).
    let mut question_scores: Vec<f32> = vec![];
    if let Some(r) = &reranker {
        // Rerank: read the question and each candidate together, keep the best few that clear the bar.
        let (r, q) = (r.clone(), search_text.clone());
        // The file name goes with the text: a contract's passages say "Service Recipient" while the question
        // names the company, which only the file name carries.
        let texts: Vec<String> = passages
            .iter()
            .map(|p| format!("{}\n{}", wm_answer::label(p), p.text))
            .collect();
        let scores = tokio::task::spawn_blocking(move || r.score(&q, &texts))
            .await
            .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))??;
        let mut ranked: Vec<(f32, PassageRef)> = scores.into_iter().zip(passages).collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Ids and scores only (never text): for the evaluation harness to see where a gold passage ranked.
        phase(
            "ranked",
            serde_json::json!({
                "ids": ranked.iter().map(|(_, p)| p.id.as_str()).collect::<Vec<_>>(),
                "scores": ranked.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
                "keep_threshold": RERANK_KEEP,
            }),
        );
        let kept: Vec<(f32, PassageRef)> = ranked
            .into_iter()
            .filter(|(sc, _)| *sc >= RERANK_KEEP)
            .take(top)
            .collect();
        question_scores = kept.iter().map(|(s, _)| *s).collect();
        passages = kept.into_iter().map(|(_, p)| p).collect();
    }

    let finish = |status: &str,
                  text: String,
                  cites: Vec<SourceCard>,
                  removed: usize,
                  model_id: Option<String>| {
        let latency = started.elapsed().as_millis() as u64;
        (status.to_owned(), text, cites, removed, model_id, latency)
    };

    if !passages.is_empty() {
        let mut files: Vec<String> = vec![];
        for p in &passages {
            let name = std::path::Path::new(&p.path)
                .file_name()
                .map_or_else(|| p.path.clone(), |n| n.to_string_lossy().into_owned());
            if !files.contains(&name) {
                files.push(name);
            }
        }
        phase(
            "reading",
            serde_json::json!({
                "passages": passages.len(),
                "documents": files.len(),
                "files": files.iter().take(4).collect::<Vec<_>>(),
                // Ids only (never text): the evaluation harness looks the passages up to tell a retrieval
                // miss from a generation or verification miss.
                "passage_ids": passages.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            }),
        );
    }

    // 2. Nothing retrieved: say so without calling the model.
    let (status, text, cites, removed, model_id, latency) = if passages.is_empty() {
        finish("not_found", String::new(), vec![], 0, None)
    } else if hooks.cancelled() {
        // Stopped before the model started: nothing was said, so there is nothing to show.
        finish("stopped", String::new(), vec![], 0, None)
    } else {
        // 3. Generate from the numbered passages.
        let (model_id, generator) = engines.generator(model, &ctx_for).await?;
        let messages = wm_answer::build_messages(question, &passages, &history);
        let g = generator.clone();
        let h = hooks.clone();
        let reply = tokio::task::spawn_blocking(move || {
            let m: Vec<(&str, &str)> = messages
                .iter()
                .map(|(r, c)| (r.as_str(), c.as_str()))
                .collect();
            g.generate(&m, MAX_NEW_TOKENS, |piece| {
                if h.cancelled() {
                    return false;
                }
                if let Some(f) = &h.on_piece {
                    f(piece);
                }
                true
            })
        })
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))??;

        // 4. Verify every sentence against the passage it cites. A stopped answer is verified too: only the
        // sentences that are already supported are kept ("cited or silent" holds when the user hits Stop).
        let stopped = hooks.cancelled();
        phase("verifying", serde_json::json!({}));
        let (ps, emb, rr) = (passages.clone(), embedder.clone(), reranker.clone());
        let q = question.to_owned();
        let threshold = if rr.is_some() {
            RERANK_SUPPORT
        } else {
            SUPPORT_THRESHOLD
        };
        let verified = tokio::task::spawn_blocking(move || {
            let scorer = SupportScorer::new(emb, rr);
            wm_answer::verify_ranked(
                &q,
                &reply.text,
                &ps,
                &question_scores,
                &scorer as &dyn Scorer,
                threshold,
                strict,
            )
        })
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?;
        match verified.status {
            Status::NotFound if stopped => finish(
                "stopped",
                String::new(),
                vec![],
                verified.removed_sentences,
                Some(model_id),
            ),
            Status::NotFound => finish(
                "not_found",
                String::new(),
                vec![],
                verified.removed_sentences,
                Some(model_id),
            ),
            Status::Complete => {
                // The last look: a second, short question to the model about the finished answer and the passages
                // it cites. It can only remove an answer (on a clear NO), never add one.
                if careful
                    && strict
                    && !stopped
                    && !check_answer(&generator, question, &verified, &passages).await
                {
                    let latency = started.elapsed().as_millis() as u64;
                    (
                        "not_found".to_owned(),
                        String::new(),
                        vec![],
                        verified.removed_sentences + 1,
                        Some(model_id),
                        latency,
                    )
                } else {
                    let cites = verified
                        .citations
                        .iter()
                        .filter_map(|c| {
                            let p = passages.iter().find(|p| p.id == c.passage_id)?;
                            Some(card(
                                c.n as u32,
                                p,
                                (c.span_start as u32, c.span_end as u32),
                                c.verified,
                                None,
                            ))
                        })
                        .collect();
                    finish(
                        if stopped { "stopped" } else { "complete" },
                        verified.text,
                        cites,
                        verified.removed_sentences,
                        Some(model_id),
                    )
                }
            }
        }
    };

    // 5. Persist the exchange.
    let message_id = store
        .add_message(
            &thread_id,
            "assistant",
            &text,
            &status,
            model_id.as_deref(),
            Some(latency),
        )
        .await?;
    let rows: Vec<CitationRow> = cites
        .iter()
        .map(|c| {
            let sha = passages
                .iter()
                .find(|p| p.id == c.passage_id)
                .map(|p| p.file_sha256.clone())
                .unwrap_or_default();
            CitationRow {
                n: c.n,
                passage_id: c.passage_id.clone(),
                file_sha256: sha,
                span_start: c.span_start,
                span_end: c.span_end,
                verified: c.verified,
            }
        })
        .collect();
    store.add_citations(&message_id, &rows).await?;
    Ok(Answer {
        thread_id,
        message_id,
        status,
        text,
        citations: cites,
        removed_sentences: removed as u32,
        model_id,
        latency_ms: latency,
    })
}

pub async fn thread_get(store: &Store, id: &str) -> AppResult<Thread> {
    let summary = store.thread_summary(id).await?;
    let mut messages = vec![];
    for m in store.thread_messages(id).await? {
        let rows = store.message_citations(&m.id).await?;
        let ids: Vec<String> = rows.iter().map(|r| r.passage_id.clone()).collect();
        let refs = store.passage_refs(&ids).await?;
        let citations = rows
            .iter()
            .map(|r| match refs.iter().find(|p| p.id == r.passage_id) {
                Some(p) => card(
                    r.n,
                    p,
                    (r.span_start, r.span_end),
                    r.verified,
                    Some(&r.file_sha256),
                ),
                // The file was re-indexed since: the passage is gone, so say the source changed.
                None => SourceCard {
                    n: r.n,
                    passage_id: r.passage_id.clone(),
                    path: String::new(),
                    file_name: String::new(),
                    page: None,
                    section: None,
                    text: String::new(),
                    span_start: r.span_start,
                    span_end: r.span_end,
                    verified: r.verified,
                    file_changed: true,
                    recognised: false,
                },
            })
            .collect();
        messages.push(ThreadMessage {
            id: m.id,
            role: m.role,
            content: m.content,
            status: m.status,
            created_at: m.created_at,
            citations,
        });
    }
    Ok(Thread { summary, messages })
}
