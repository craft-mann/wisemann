//! Hybrid search (M4): BM25 keywords and vector similarity, merged by reciprocal rank fusion.
//! No model code here: the caller passes the question's vector, so this is testable with made-up vectors
//! and works in keyword-only mode when no search model is installed yet.

use std::collections::HashMap;

use wm_store::{PassageRef, Store};
use wm_types::AppResult;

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

/// The `n` most similar vectors by dot product (vectors are L2-normalised, so this is cosine similarity).
pub fn top_cosine(query: &[f32], vecs: &[(String, Vec<f32>)], n: usize) -> Vec<(String, f32)> {
    let mut scored: Vec<(String, f32)> = vecs
        .iter()
        .filter(|(_, v)| v.len() == query.len())
        .map(|(id, v)| (id.clone(), query.iter().zip(v).map(|(a, b)| a * b).sum()))
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scored.truncate(n);
    scored
}

/// How many candidates each list contributes before fusion.
const CANDIDATES: u32 = 30;

/// Search one collection. `question_vec` is the question embedded with `model_id` (None for keyword-only).
/// Returns up to `top` passages, best first.
pub async fn search(
    store: &Store,
    collection_id: &str,
    question: &str,
    question_vec: Option<&[f32]>,
    model_id: &str,
    top: usize,
) -> AppResult<Vec<Hit>> {
    let keyword: Vec<String> = store
        .keyword_search(collection_id, question, CANDIDATES)
        .await?
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let vector: Vec<String> = match question_vec {
        Some(q) => {
            let all = store.vectors_of(collection_id, model_id).await?;
            top_cosine(q, &all, CANDIDATES as usize)
                .into_iter()
                .map(|(id, _)| id)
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

    #[test]
    fn cosine_ranks_and_skips_wrong_sized_vectors() {
        let vecs = vec![
            ("near".to_string(), vec![0.9, 0.1]),
            ("far".to_string(), vec![0.0, 1.0]),
            ("odd".to_string(), vec![1.0, 0.0, 0.0]),
        ];
        let r = top_cosine(&[1.0, 0.0], &vecs, 5);
        assert_eq!(
            r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            ["near", "far"]
        );
    }

    async fn corpus() -> (tempfile::TempDir, Store, String) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(&d.path().join("w.db")).await.unwrap();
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
            s.put_vectors("m", &[(id, v)]).await.unwrap();
        }
        (d, s, c.id)
    }

    #[tokio::test]
    async fn keywords_find_exact_terms_and_ignore_diacritics() {
        let (_d, s, c) = corpus().await;
        let h = search(&s, &c, "annual leave", None, "m", 5).await.unwrap();
        assert_eq!(h[0].passage.path, "/x/leave.txt");
        assert!(h[0].by_keyword && !h[0].by_vector);
        assert_eq!(h[0].passage.page, Some(1));
        // "nghi phep" without accents finds "nghỉ phép".
        let h = search(&s, &c, "nghi phep", None, "m", 5).await.unwrap();
        assert_eq!(h[0].passage.path, "/x/viet.txt");
    }

    #[tokio::test]
    async fn vectors_find_meaning_without_shared_words_and_fusion_combines_both() {
        let (_d, s, c) = corpus().await;
        // The question shares no word with the passages; only its vector points at the leave passages.
        let h = search(&s, &c, "vacation entitlement", Some(&[1.0, 0.0]), "m", 3)
            .await
            .unwrap();
        assert_eq!(h[0].passage.path, "/x/leave.txt");
        assert!(h[0].by_vector && !h[0].by_keyword);
        assert_eq!(h[1].passage.path, "/x/viet.txt");
        // Both signals agree on the leave passage: it leads and carries both flags.
        let h = search(&s, &c, "annual leave", Some(&[1.0, 0.0]), "m", 3)
            .await
            .unwrap();
        assert!(h[0].by_keyword && h[0].by_vector);
        // Another collection's question finds nothing here.
        assert!(search(&s, "nope", "annual", None, "m", 3)
            .await
            .unwrap()
            .is_empty());
    }
}
