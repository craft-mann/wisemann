//! Hybrid search (M4): BM25 keywords and vector similarity, merged by reciprocal rank fusion.
//! No model code here: the caller passes the question's vector, so this is testable with made-up vectors
//! and works in keyword-only mode when no search model is installed yet.

use std::collections::HashMap;

mod vector;

pub use vector::{VectorIndex, VectorItem};
use wm_store::{PassageRef, Store, ToEmbed};
use wm_types::{AppResult, AskFilter};

/// One search result with how it was found.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub passage: PassageRef,
    pub score: f64,
    pub by_keyword: bool,
    pub by_vector: bool,
}

/// Reciprocal rank fusion: each list adds `1 / (k + rank)` per item. `k = 60` is the standard value; it
/// keeps one list's top spot from drowning the other's. Items are ids, best first in each list.
pub fn rrf(lists: &[Vec<String>], k: f64) -> Vec<(String, f64)> {
    let mut score: HashMap<&str, f64> = HashMap::new();
    for list in lists {
        for (rank, id) in list.iter().enumerate() {
            *score.entry(id).or_insert(0.0) += 1.0 / (k + rank as f64 + 1.0);
        }
    }
    let mut out: Vec<(String, f64)> = score.into_iter().map(|(i, s)| (i.to_owned(), s)).collect();
    // Ties break by id so results are stable between runs.
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// Store computed vectors: into the index, then the ledger that says they are there.
pub async fn store_vectors(
    store: &Store,
    index: &VectorIndex,
    model_id: &str,
    batch: Vec<(ToEmbed, Vec<f32>)>,
) -> AppResult<()> {
    let ledger: Vec<(String, usize)> = batch
        .iter()
        .map(|(p, v)| (p.passage_id.clone(), v.len()))
        .collect();
    let items: Vec<VectorItem> = batch
        .into_iter()
        .map(|(p, v)| VectorItem {
            passage_id: p.passage_id,
            collection_id: p.collection_id,
            vector: v,
        })
        .collect();
    // Index first: a crash in between leaves the passage queued, so it is embedded again, never missing.
    index.add(model_id, &items).await?;
    store.mark_embedded(model_id, &ledger).await
}

/// Drop index entries whose passage was removed (file re-indexed or deleted, collection deleted).
pub async fn prune(store: &Store, index: &VectorIndex, model_id: &str) -> AppResult<usize> {
    let have = index.ids(model_id).await?;
    let live = store.embedded_ids(model_id).await?;
    let stale: Vec<String> = have.difference(&live).cloned().collect();
    index.remove(model_id, &stale).await
}

/// How many candidates each list contributes before fusion.
const CANDIDATES: u32 = 30;

/// Search one collection. `question_vec` is the question embedded with `model_id` (None for keyword-only).
/// Returns up to `top` passages, best first.
// One call carries the whole query (scope, text, vector, model, size, filter); a struct would only rename them.
#[allow(clippy::too_many_arguments)]
pub async fn search(
    store: &Store,
    index: &VectorIndex,
    collection_id: &str,
    question: &str,
    question_vec: Option<&[f32]>,
    model_id: &str,
    top: usize,
    filter: &AskFilter,
) -> AppResult<Vec<Hit>> {
    let keyword: Vec<String> = store
        .keyword_search(collection_id, question, CANDIDATES, filter)
        .await?
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let vector: Vec<String> = match question_vec {
        Some(q) => {
            // Ask for extra: entries of passages that changed since, or that the filter excludes, are dropped
            // below. With a filter the nearest vectors may mostly be excluded, so look much further.
            let reach = if filter.is_empty() { 2 } else { 12 };
            let near = index
                .nearest(model_id, collection_id, q, CANDIDATES as usize * reach)
                .await?;
            let ids: Vec<String> = near.iter().map(|(id, _)| id.clone()).collect();
            let live = store.live_passages_matching(&ids, filter).await?;
            ids.into_iter()
                .filter(|id| live.contains(id))
                .take(CANDIDATES as usize)
                .collect()
        }
        None => vec![],
    };
    let fused = rrf(&[keyword.clone(), vector.clone()], 60.0);
    let ids: Vec<String> = fused.iter().take(top).map(|(id, _)| id.clone()).collect();
    let refs = store.passage_refs(&ids).await?;
    let by_id: HashMap<&str, &PassageRef> = refs.iter().map(|r| (r.id.as_str(), r)).collect();
    Ok(fused
        .iter()
        .take(top)
        .filter_map(|(id, score)| {
            by_id.get(id.as_str()).map(|p| Hit {
                passage: (*p).clone(),
                score: *score,
                by_keyword: keyword.contains(id),
                by_vector: vector.contains(id),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn rrf_rewards_agreement_over_a_single_first_place() {
        // "b" is second in both lists; "a" and "c" are each first in one list only.
        let r = rrf(&[ids(&["a", "b"]), ids(&["c", "b"])], 60.0);
        assert_eq!(r[0].0, "b");
        assert_eq!(r.len(), 3);
        let again = rrf(&[ids(&["a", "b"]), ids(&["c", "b"])], 60.0);
        assert_eq!(r, again, "stable");
    }

    #[test]
    fn rrf_with_one_empty_list_is_the_other_list() {
        let r = rrf(&[ids(&["x", "y", "z"]), vec![]], 60.0);
        assert_eq!(
            r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            ["x", "y", "z"]
        );
    }

    async fn corpus() -> (tempfile::TempDir, Store, VectorIndex, String) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(&d.path().join("w.db")).await.unwrap();
        let ix = VectorIndex::open(&d.path().join("vectors")).await.unwrap();
        let c = s.create_collection("c", "m").await.unwrap();
        let src = s.add_source(&c.id, "/x", "folder", true).await.unwrap();
        for (i, (name, text, v)) in [
            (
                "leave.txt",
                "Employees receive twenty five days of annual leave",
                vec![1.0f32, 0.0],
            ),
            (
                "cost.txt",
                "Hosting costs twelve hundred dollars per month",
                vec![0.0, 1.0],
            ),
            (
                "viet.txt",
                "Chính sách nghỉ phép hàng năm của công ty",
                vec![0.95, 0.05],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let f = s
                .queue_file(
                    &src.id,
                    &format!("/x/{name}"),
                    "text/plain",
                    1,
                    1,
                    "queued",
                    None,
                )
                .await
                .unwrap();
            s.commit_file(
                &f,
                &format!("sha{i}"),
                "ok",
                None,
                None,
                &[wm_store::NewPassage {
                    text: text.into(),
                    page: Some(i as u32 + 1),
                    section: None,
                    char_start: 0,
                    char_end: text.len(),
                    token_count: 8,
                    recognised: false,
                }],
            )
            .await
            .unwrap();
            let p = s.passages_of(&f).await.unwrap();
            assert_eq!(p.len(), 1);
            let f2 = f.clone();
            let id: String = s
                .run(move |c| {
                    c.query_row("SELECT id FROM passage WHERE file_id = ?", [f2], |r| {
                        r.get(0)
                    })
                })
                .await
                .unwrap();
            let item = ToEmbed {
                passage_id: id,
                collection_id: c.id.clone(),
                text: String::new(),
            };
            store_vectors(&s, &ix, "m", vec![(item, v)]).await.unwrap();
        }
        (d, s, ix, c.id)
    }

    #[tokio::test]
    async fn keywords_find_exact_terms_and_ignore_diacritics() {
        let (_d, s, ix, c) = corpus().await;
        let h = search(
            &s,
            &ix,
            &c,
            "annual leave",
            None,
            "m",
            5,
            &AskFilter::default(),
        )
        .await
        .unwrap();
        assert_eq!(h[0].passage.path, "/x/leave.txt");
        assert!(h[0].by_keyword && !h[0].by_vector);
        assert_eq!(h[0].passage.page, Some(1));
        // "nghi phep" without accents finds "nghỉ phép".
        let h = search(
            &s,
            &ix,
            &c,
            "nghi phep",
            None,
            "m",
            5,
            &AskFilter::default(),
        )
        .await
        .unwrap();
        assert_eq!(h[0].passage.path, "/x/viet.txt");
    }

    #[tokio::test]
    async fn vectors_find_meaning_without_shared_words_and_fusion_combines_both() {
        let (_d, s, ix, c) = corpus().await;
        // The question shares no word with the passages; only its vector points at the leave passages.
        let h = search(
            &s,
            &ix,
            &c,
            "vacation entitlement",
            Some(&[1.0, 0.0]),
            "m",
            3,
            &AskFilter::default(),
        )
        .await
        .unwrap();
        assert_eq!(h[0].passage.path, "/x/leave.txt");
        assert!(h[0].by_vector && !h[0].by_keyword);
        assert_eq!(h[1].passage.path, "/x/viet.txt");
        // Both signals agree on the leave passage: it leads and carries both flags.
        let h = search(
            &s,
            &ix,
            &c,
            "annual leave",
            Some(&[1.0, 0.0]),
            "m",
            3,
            &AskFilter::default(),
        )
        .await
        .unwrap();
        assert!(h[0].by_keyword && h[0].by_vector);
        // Another collection's question finds nothing here.
        assert!(search(
            &s,
            &ix,
            "nope",
            "annual",
            None,
            "m",
            3,
            &AskFilter::default()
        )
        .await
        .unwrap()
        .is_empty());
    }

    #[tokio::test]
    async fn stale_vectors_are_ignored_then_pruned() {
        let (_d, s, ix, c) = corpus().await;
        assert_eq!(ix.count("m").await.unwrap(), 3);
        // The leave file is re-indexed: its old passage (and ledger row) is gone, the old vector lingers.
        let f = s
            .list_files(&c, None)
            .await
            .unwrap()
            .into_iter()
            .find(|f| f.path.ends_with("leave.txt"))
            .unwrap();
        s.commit_file(&f.id, "new", "ok", None, None, &[])
            .await
            .unwrap();
        let h = search(
            &s,
            &ix,
            &c,
            "vacation entitlement",
            Some(&[1.0, 0.0]),
            "m",
            3,
            &AskFilter::default(),
        )
        .await
        .unwrap();
        assert!(h.iter().all(|x| !x.passage.path.ends_with("leave.txt")));
        assert_eq!(prune(&s, &ix, "m").await.unwrap(), 1);
        assert_eq!(ix.count("m").await.unwrap(), 2);
    }
}
