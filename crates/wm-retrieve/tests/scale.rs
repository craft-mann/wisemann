//! NFR-PERF-03: hybrid retrieval (keyword + vector + fusion) at 100,000 passages must answer in 400 ms.
//! Heavy (a few minutes to build), so it only runs on request:
//! `cargo test -p wm-retrieve --release --test scale -- --ignored --nocapture`
//! The reranker is not included: it is a separate, model-bound step measured with the real models.

use std::time::Instant;
use wm_retrieve::{search, store_vectors, VectorIndex};
use wm_store::{NewPassage, Store, ToEmbed};
use wm_types::AskFilter;

const FILES: usize = 100;
const PER_FILE: usize = 1000;
const DIM: usize = 1024;

/// Small deterministic generator so the corpus is the same every run.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn unit(&mut self) -> f32 {
        (self.next() % 20001) as f32 / 10000.0 - 1.0
    }
}

#[tokio::test]
#[ignore = "builds a 100,000-passage index; run on request"]
async fn hybrid_search_at_100k_passages_stays_under_400ms() {
    let d = tempfile::tempdir().unwrap();
    let store = Store::open(&d.path().join("w.db")).await.unwrap();
    let index = VectorIndex::open(&d.path().join("vectors")).await.unwrap();
    let c = store.create_collection("big", "m").await.unwrap();
    let src = store.add_source(&c.id, "/x", "folder", true).await.unwrap();
    let words: Vec<String> = (0..5000).map(|i| format!("w{i}x")).collect();
    let mut rng = Lcg(7);
    let built = Instant::now();
    for f in 0..FILES {
        let file = store
            .queue_file(
                &src.id,
                &format!("/x/f{f}.txt"),
                "text/plain",
                1,
                1,
                "queued",
                None,
            )
            .await
            .unwrap();
        let passages: Vec<NewPassage> = (0..PER_FILE)
            .map(|_| {
                let text = (0..60)
                    .map(|_| words[rng.next() as usize % words.len()].as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                NewPassage {
                    char_end: text.len(),
                    text,
                    page: Some(1),
                    section: None,
                    char_start: 0,
                    token_count: 80,
                    recognised: false,
                }
            })
            .collect();
        store
            .commit_file(&file, &format!("sha{f}"), "ok", None, None, &passages)
            .await
            .unwrap();
        let ids: Vec<String> = {
            let file = file.clone();
            store
                .run(move |c| {
                    c.prepare("SELECT id FROM passage WHERE file_id = ?")?
                        .query_map([file], |r| r.get(0))?
                        .collect::<Result<_, _>>()
                })
                .await
                .unwrap()
        };
        let batch = ids
            .into_iter()
            .map(|id| {
                let v: Vec<f32> = (0..DIM).map(|_| rng.unit()).collect();
                (
                    ToEmbed {
                        passage_id: id,
                        collection_id: c.id.clone(),
                        text: String::new(),
                    },
                    v,
                )
            })
            .collect();
        store_vectors(&store, &index, "m", batch).await.unwrap();
    }
    eprintln!(
        "built {} passages in {:.0?}",
        FILES * PER_FILE,
        built.elapsed()
    );

    let mut times = vec![];
    for q in 0..30 {
        let text = format!(
            "{} {} {}",
            words[q * 7],
            words[q * 13 + 1],
            words[q * 31 + 2]
        );
        let v: Vec<f32> = (0..DIM).map(|_| rng.unit()).collect();
        let t = Instant::now();
        let hits = search(
            &store,
            &index,
            &c.id,
            &text,
            Some(&v),
            "m",
            40,
            &AskFilter::default(),
        )
        .await
        .unwrap();
        times.push(t.elapsed());
        assert!(!hits.is_empty());
    }
    times.sort();
    let (p50, p95) = (times[times.len() / 2], times[times.len() * 95 / 100]);
    eprintln!("search over 100k passages: p50 {p50:.0?}, p95 {p95:.0?}");
    assert!(
        p95.as_millis() <= 400,
        "p95 {p95:?} is over the 400 ms budget"
    );
}
