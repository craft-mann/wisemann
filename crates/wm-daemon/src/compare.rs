//! "Compare side by side" (FR-CMP-01/02): take the passages an answer cited, ask the model for a summary, an
//! aspect table and which passage a later document removes, then keep only what the passages support.

use std::sync::Arc;
use std::time::Instant;

use wm_answer::compare::{build_messages, parse, verify_proposal, MAX_COLUMNS};
use wm_answer::Scorer;
use wm_store::{PassageRef, Store};
use wm_types::{AppError, AppResult, Comparison, ErrorCode};

use crate::ask::{RERANK_SUPPORT, SUPPORT_THRESHOLD};
use crate::engines::{Engines, SupportScorer};

/// New tokens the model may write for one comparison (a short table and a sentence).
const MAX_NEW_TOKENS: usize = 900;

pub async fn compare(
    store: &Store,
    engines: &Arc<Engines>,
    ctx_for: impl Fn(&str) -> u32,
    model: Option<&str>,
    message_id: &str,
) -> AppResult<Comparison> {
    let started = Instant::now();
    let Some(question) = store.message_question(message_id).await? else {
        return Err(AppError::new(ErrorCode::NotFound, "message"));
    };
    let rows = store.message_citations(message_id).await?;
    let ids: Vec<String> = rows.iter().map(|r| r.passage_id.clone()).collect();
    let refs = store.passage_refs(&ids).await?;

    // Up to three passages from different documents, in the order the answer cited them; a passage whose
    // file changed since is gone and is skipped. If the answer leaned on one document only, other passages
    // of it fill the second column.
    let mut chosen: Vec<(PassageRef, (usize, usize))> = vec![];
    for pass in 0..2 {
        for r in &rows {
            if chosen.len() >= MAX_COLUMNS {
                break;
            }
            let Some(p) = refs.iter().find(|p| p.id == r.passage_id) else {
                continue;
            };
            let taken = chosen.iter().any(|(c, _)| c.id == p.id);
            let same_file = chosen.iter().any(|(c, _)| c.file_id == p.file_id);
            if !taken && (pass == 1 || !same_file) {
                chosen.push((p.clone(), (r.span_start as usize, r.span_end as usize)));
            }
        }
        if chosen.len() >= 2 {
            break;
        }
    }
    if chosen.len() < 2 {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "a comparison needs an answer that cites at least two passages",
        ));
    }
    let passages: Vec<PassageRef> = chosen.iter().map(|(p, _)| p.clone()).collect();
    let spans: Vec<(usize, usize)> = chosen.iter().map(|(_, s)| *s).collect();

    let (model_id, generator) = engines.generator(model, ctx_for).await?;
    let mut messages = build_messages(&question, &passages);
    let mut proposal = None;
    for attempt in 0..2 {
        let msgs = messages.clone();
        let g = generator.clone();
        let reply = tokio::task::spawn_blocking(move || {
            let m: Vec<(&str, &str)> = msgs.iter().map(|(r, c)| (r.as_str(), c.as_str())).collect();
            g.generate(&m, MAX_NEW_TOKENS, |_| true)
        })
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))??;
        proposal = parse(&reply.text);
        if proposal.is_some() {
            break;
        }
        if attempt == 0 {
            messages.push(("assistant".to_owned(), reply.text));
            messages.push((
                "user".to_owned(),
                "That was not valid JSON. Reply with the JSON object only.".to_owned(),
            ));
        }
    }
    let Some(proposal) = proposal else {
        return Err(AppError::new(
            ErrorCode::Internal,
            "the model did not return a comparison",
        ));
    };

    let (embedder, reranker) = (engines.embedder().await, engines.reranker().await);
    let threshold = if reranker.is_some() {
        RERANK_SUPPORT
    } else {
        SUPPORT_THRESHOLD
    };
    let mut comparison = tokio::task::spawn_blocking(move || {
        let scorer = SupportScorer::new(embedder, reranker);
        verify_proposal(
            &proposal,
            &passages,
            &spans,
            &scorer as &dyn Scorer,
            threshold,
        )
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?;
    comparison.message_id = message_id.to_owned();
    comparison.model_id = Some(model_id);
    comparison.latency_ms = started.elapsed().as_millis() as u64;
    Ok(comparison)
}
