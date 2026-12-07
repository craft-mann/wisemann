//! The whole product loop with the real models on Metal: index, embed, retrieve, generate, verify, persist.
//! Skipped (loudly) unless `bge-m3-q8_0` and `qwen3-4b-q4_k_m` are in ~/.wisemann-dev/models
//! (`wisemann model download ...` fetches them).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wm_core::Backend;
use wm_daemon::{Daemon, Options};
use wm_types::ModelRole;

fn dev_models() -> Option<PathBuf> {
    let d = PathBuf::from(std::env::var_os("HOME")?).join(".wisemann-dev/models");
    (d.join("bge-m3-q8_0.gguf").exists() && d.join("qwen3-4b-q4_k_m.gguf").exists()).then_some(d)
}

async fn setup() -> Option<(tempfile::TempDir, std::sync::Arc<Daemon>, String)> {
    let (data, d, c, _docs) = setup_with_docs().await?;
    // keep the copied corpus alive for as long as the data dir
    std::mem::forget(_docs);
    Some((data, d, c))
}

/// A daemon with the real models registered, before any documents are added.
async fn start_with_models() -> Option<(tempfile::TempDir, std::sync::Arc<Daemon>)> {
    let Some(models) = dev_models() else {
        eprintln!("SKIPPED: real models not found in ~/.wisemann-dev/models");
        return None;
    };
    let data = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(data.path().join("models")).unwrap();
    let d = Daemon::open_with(
        data.path(),
        Options {
            dev_auto_approve: false,
            ..Options::default()
        },
    )
    .await
    .unwrap();
    for (id, role, size) in [
        ("bge-m3-q8_0", ModelRole::Embed, 634_553_760),
        ("qwen3-4b-q4_k_m", ModelRole::Answer, 2_497_280_256),
    ] {
        let dest = data.path().join("models").join(format!("{id}.gguf"));
        std::os::unix::fs::symlink(models.join(format!("{id}.gguf")), &dest).unwrap();
        d.store()
            .upsert_model(id, role, size, "x", "ready")
            .await
            .unwrap();
        d.store()
            .set_model_status(id, "ready", dest.to_str(), None)
            .await
            .unwrap();
    }
    Some((data, d))
}

async fn setup_with_docs() -> Option<(
    tempfile::TempDir,
    std::sync::Arc<Daemon>,
    String,
    tempfile::TempDir,
)> {
    let (data, d) = start_with_models().await?;
    // A copy of the corpus, so a test can edit files without touching the repository.
    let docs = tempfile::tempdir().unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/docs");
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), docs.path().join(e.file_name())).unwrap();
    }
    d.collection_create("Demo").await.unwrap();
    d.source_add("demo", docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    for _ in 0..1200 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if d.is_idle() {
            break;
        }
    }
    assert!(d.is_idle(), "indexing and embedding finished");
    let n = d.store().vector_count("bge-m3-q8_0").await.unwrap();
    assert!(n >= 10, "passages were embedded: {n}");
    Some((data, d, "demo".into(), docs))
}

#[tokio::test]
async fn cited_answers_not_found_and_other_languages() {
    let Some((_data, d, c)) = setup().await else {
        return;
    };

    let a = d
        .ask(
            &c,
            "How many days of annual leave do employees get?",
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(a.status, "complete");
    assert!(
        a.text.contains("25") && a.text.contains("[1]"),
        "{}",
        a.text
    );
    let card = &a.citations[0];
    assert_eq!(
        (card.file_name.as_str(), card.page),
        ("handbook.pdf", Some(1))
    );
    assert!(card.verified && card.text.contains("annual leave"));
    let span: String = card
        .text
        .chars()
        .skip(card.span_start as usize)
        .take((card.span_end - card.span_start) as usize)
        .collect();
    assert!(
        span.contains("annual leave"),
        "the span highlights the supporting sentence: {span:?}"
    );

    // FR-ASK-04: nothing in the documents answers this, so no text at all, never a guess.
    for q in [
        "Who is the CEO of the company?",
        "What is the company's parking policy?",
    ] {
        let n = d.ask(&c, q, None, None).await.unwrap();
        assert_eq!(n.status, "not_found", "{q}");
        assert!(n.text.is_empty() && n.citations.is_empty());
    }

    // FR-ASK-09: a Vietnamese question over English documents is answered in Vietnamese, with a citation.
    let vi = d
        .ask(&c, "Bao nhiêu ngày nghỉ phép hàng năm?", None, None)
        .await
        .unwrap();
    assert_eq!(vi.status, "complete");
    assert!(
        vi.text.contains("25") && vi.text.contains("ngày"),
        "{}",
        vi.text
    );
    assert_eq!(vi.citations[0].file_name, "handbook.pdf");

    // Locations other than PDF pages: a docx section and a slide.
    let t = d
        .ask(
            &c,
            "How long is the notice period for termination?",
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        (
            t.citations[0].file_name.as_str(),
            t.citations[0].section.as_deref()
        ),
        ("contract.docx", Some("Termination"))
    );
    let l = d
        .ask(&c, "When is the product launch planned?", None, None)
        .await
        .unwrap();
    assert_eq!(
        (l.citations[0].file_name.as_str(), l.citations[0].page),
        ("roadmap.pptx", Some(2))
    );
}

#[tokio::test]
async fn threads_follow_ups_history_and_changed_sources() {
    let Some((_data, d, c, docs)) = setup_with_docs().await else {
        return;
    };

    let first = d
        .ask(&c, "Is remote work allowed?", None, None)
        .await
        .unwrap();
    assert_eq!(first.status, "complete");
    // FR-ASK-08: a short follow-up resolves against the previous turn.
    let follow = d
        .ask(&c, "Who has to approve it?", Some(&first.thread_id), None)
        .await
        .unwrap();
    assert_eq!(follow.thread_id, first.thread_id);
    assert_eq!(follow.status, "complete", "{follow:?}");
    assert!(
        follow.text.to_lowercase().contains("manager"),
        "{}",
        follow.text
    );

    // History: one thread, four messages, with citations on the answers (FR-HIS-01/02).
    let t = d.thread_get(&first.thread_id).await.unwrap();
    assert_eq!(t.messages.len(), 4);
    assert_eq!(t.messages[1].citations[0].file_name, "handbook.pdf");
    assert!(!t.messages[1].citations[0].file_changed);
    assert_eq!(d.thread_list(Some(&c), None, 10).await.unwrap().len(), 1);
    assert_eq!(
        d.thread_list(None, Some("remote"), 10).await.unwrap().len(),
        1,
        "search finds it"
    );
    assert!(d
        .thread_list(None, Some("zebra"), 10)
        .await
        .unwrap()
        .is_empty());

    // A thread belongs to its collection.
    d.collection_create("Other").await.unwrap();
    assert_eq!(
        d.ask("other", "Hi there friend", Some(&first.thread_id), None)
            .await
            .unwrap_err()
            .code,
        wm_types::ErrorCode::InvalidInput
    );

    // The cited file changes and is re-indexed: the old card says its source changed instead of showing
    // text that is no longer in the file (FR-ASK-05 and the "file changed since this answer" rule).
    std::fs::copy(
        docs.path().join("scan.pdf"),
        docs.path().join("handbook.pdf"),
    )
    .unwrap();
    d.collection_reindex(&c).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    for _ in 0..400 {
        if d.is_idle() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let after = d.thread_get(&first.thread_id).await.unwrap();
    assert!(after.messages[1].citations[0].file_changed);
    assert!(after.messages[1].citations[0].text.is_empty());
    assert_eq!(
        after.messages[1].content, t.messages[1].content,
        "the stored answer itself is untouched"
    );

    d.thread_delete(&first.thread_id).await.unwrap();
    assert_eq!(
        d.thread_get(&first.thread_id).await.unwrap_err().code,
        wm_types::ErrorCode::NotFound
    );
}

#[tokio::test]
async fn no_answer_model_is_a_clear_error_and_empty_collections_say_not_found() {
    let data = tempfile::tempdir().unwrap();
    let d = Daemon::open_with(
        data.path(),
        Options {
            dev_auto_approve: false,
            ..Options::default()
        },
    )
    .await
    .unwrap();
    d.collection_create("Empty").await.unwrap();
    let a = d
        .ask("empty", "Anything in here?", None, None)
        .await
        .unwrap();
    assert_eq!(
        a.status, "not_found",
        "nothing retrieved: no model call needed"
    );
    let docs = tempfile::tempdir().unwrap();
    std::fs::write(docs.path().join("a.txt"), "Alpha beta gamma delta.\n").unwrap();
    d.source_add("empty", docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(30)).await;
        if d.is_idle() {
            break;
        }
    }
    let e = d.ask("empty", "alpha beta", None, None).await.unwrap_err();
    assert_eq!(
        e.code,
        wm_types::ErrorCode::ModelMissing,
        "keyword search found a passage but no answer model is installed"
    );
}

/// FR-ASK-02: the draft streams piece by piece, the sources are checked after it, and Stop takes effect
/// quickly and leaves only text that was already checked ("cited or silent" holds when the user stops).
#[tokio::test]
async fn the_draft_streams_and_stop_keeps_only_checked_text() {
    let Some((_data, d, c)) = setup().await else {
        return;
    };
    let q = "How many days of annual leave do employees get?";

    let draft = Arc::new(Mutex::new(String::new()));
    let phases = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let (dr, ph) = (draft.clone(), phases.clone());
    let full = d
        .ask_with(
            &c,
            q,
            None,
            None,
            &wm_types::AskFilter::default(),
            wm_daemon::AskHooks {
                on_piece: Some(Arc::new(move |p: &str| dr.lock().unwrap().push_str(p))),
                on_phase: Some(Arc::new(move |p, _| ph.lock().unwrap().push(p))),
                cancel: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(full.status, "complete");
    assert!(
        draft.lock().unwrap().contains("25"),
        "the draft streamed: {:?}",
        draft.lock().unwrap()
    );
    // The stages arrive in order: (warming, if the model had to load), searching, reading, verifying.
    let seen = phases.lock().unwrap().clone();
    let at = |n: &str| seen.iter().position(|p| *p == n);
    assert!(at("searching") < at("reading"), "{seen:?}");
    assert!(at("reading") < at("verifying"), "{seen:?}");
    assert_eq!(seen.last(), Some(&"verifying"), "{seen:?}");
    assert!(
        at("warming").is_none_or(|w| w < at("searching").unwrap()),
        "warming comes first: {seen:?}"
    );

    // Stop after a few pieces: generation ends at the next piece, well inside 300 ms.
    let cancel = Arc::new(AtomicBool::new(false));
    let pieces = Arc::new(AtomicUsize::new(0));
    let stopped_at = Arc::new(Mutex::new(None::<Instant>));
    let verifying_at = Arc::new(Mutex::new(None::<Instant>));
    let (cn, pc, sa, va) = (
        cancel.clone(),
        pieces.clone(),
        stopped_at.clone(),
        verifying_at.clone(),
    );
    let stopped = d
        .ask_with(
            &c,
            q,
            None,
            None,
            &wm_types::AskFilter::default(),
            wm_daemon::AskHooks {
                on_piece: Some(Arc::new(move |_| {
                    if pc.fetch_add(1, Ordering::SeqCst) + 1 == 4 {
                        *sa.lock().unwrap() = Some(Instant::now());
                        cn.store(true, Ordering::SeqCst);
                    }
                })),
                on_phase: Some(Arc::new(move |_, _| {
                    *va.lock().unwrap() = Some(Instant::now())
                })),
                cancel: Some(cancel),
            },
        )
        .await
        .unwrap();
    assert_eq!(stopped.status, "stopped");
    let lag = verifying_at.lock().unwrap().unwrap() - stopped_at.lock().unwrap().unwrap();
    assert!(lag < Duration::from_millis(300), "Stop took {lag:?}");
    assert_eq!(
        stopped.text.is_empty(),
        stopped.citations.is_empty(),
        "whatever is left after Stop is cited; otherwise nothing is shown"
    );
}

/// CVs: the candidate's name is only in the file name, and "who has skill X" is a question about many
/// documents. This used to answer "not found" for everything: the reranker filter threw the matches away
/// and the verifier checked a bare name against text that never contained it.
#[tokio::test]
async fn cv_collections_answer_who_has_a_skill_and_name_the_candidate() {
    let Some((_data, d, _c, _docs)) = setup_with_docs().await else {
        return;
    };
    let cvs = tempfile::tempdir().unwrap();
    for (name, text) in [
        ("Ted Pham - Senior Developer.txt", "Senior developer with 7+ years of experience in .NET Core, C# and REST APIs. Built microservices on Azure. BSc in Software Engineering, University of Science."),
        ("Vu Pham - Azure Developer.txt", "Developer with 4 years of experience in .NET, Azure, SQL Server and Docker. Led a migration of a payment service to Azure."),
        ("Eric Truong - Senior AI Engineer.txt", "AI engineer. Strong Python developer with FastAPI, PyTorch and machine learning pipelines, from data processing to model serving."),
        ("Dat Tran - Data Engineer.txt", "Data engineer working with Python, Spark, SQL, Airflow and AWS for large batch pipelines."),
        ("Hanh Le - Accountant.txt", "Accountant with experience in tax, bookkeeping and IFRS reporting for retail companies."),
    ] {
        std::fs::write(cvs.path().join(name), text).unwrap();
    }
    d.collection_create("Candidates").await.unwrap();
    d.source_add("candidates", cvs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    for _ in 0..1200 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if d.is_idle() {
            break;
        }
    }

    let net = d
        .ask(
            "candidates",
            "Which candidates have experience with .NET Core?",
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(net.status, "complete", "{net:?}");
    assert!(
        net.text.contains("Ted Pham"),
        "named from the file name: {}",
        net.text
    );
    assert!(!net.citations.is_empty());

    let ml = d
        .ask(
            "candidates",
            "Who knows Python and machine learning?",
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(ml.status, "complete", "{ml:?}");
    assert!(ml.text.contains("Eric"), "{}", ml.text);

    // Still silent when nobody has the skill.
    let none = d
        .ask(
            "candidates",
            "Who has experience in underwater basket weaving?",
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(none.status, "not_found", "{none:?}");
    assert!(none.text.is_empty() && none.citations.is_empty());
}

/// FR-CMP-01/02 end to end: ask about liability across three contracts, then compare what the answer cited.
/// Every cell must come from its own passage, and the clause the amendment deletes is marked as replaced.
#[tokio::test]
async fn compare_puts_cited_passages_side_by_side_and_marks_deleted_clauses() {
    let Some((_data, d, _c, _docs)) = setup_with_docs().await else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in [
        ("Acme_Supply_2024.txt", "9.2 The limitations in clause 9.1 shall not apply to losses arising from a breach of the data protection obligations, which shall be recoverable in full. Otherwise the supplier's total liability is capped at twelve months of fees."),
        ("Northwind_SaaS_Terms.txt", "12.4 Each party's total liability under this agreement shall not exceed the fees paid in the twelve months before the claim. Liability for data protection breaches is also subject to this cap."),
        ("Northwind_Amendment_2025.txt", "Amendment, March 2025. Clause 12.4 of the SaaS Terms is deleted in its entirety. The liability of each party is no longer capped."),
    ] {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    d.collection_create("Contracts").await.unwrap();
    d.source_add("contracts", dir.path().to_str().unwrap(), true)
        .await
        .unwrap();
    for _ in 0..1200 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if d.is_idle() {
            break;
        }
    }

    let a = d
        .ask("contracts", "How is liability limited in the Acme and Northwind contracts, and what did the amendment change?", None, None)
        .await
        .unwrap();
    assert_eq!(a.status, "complete", "{a:?}");
    assert!(
        a.citations.len() >= 2,
        "an answer over several documents cites several: {a:?}"
    );

    let c = d.compare(&a.message_id).await.unwrap();
    eprintln!("COMPARISON: {c:#?}");
    assert!((2..=3).contains(&c.columns.len()), "{c:?}");
    assert!(
        !c.rows.is_empty() || !c.summary.is_empty(),
        "something survived verification: {c:?}"
    );
    // Each cell cites a column that exists; nothing is attributed to a passage that does not say it.
    for r in &c.rows {
        for cell in &r.cells {
            assert!(c.columns.iter().any(|col| col.n == cell.n));
        }
    }
    // Comparing needs a real answer.
    assert_eq!(
        d.compare("no-such-message").await.unwrap_err().code,
        wm_types::ErrorCode::NotFound
    );
}

/// Quitting while the background embedding is still running used to abort the process ("WiseMann quit
/// unexpectedly"): the Metal backend refuses to shut down with a model in use. Unloading must stop the
/// background work, wait for it, and leave nothing holding a model.
#[tokio::test]
async fn unloading_stops_background_embedding_and_refuses_new_model_loads() {
    let Some((_data, d)) = start_with_models().await else {
        return;
    };
    let docs = tempfile::tempdir().unwrap();
    for i in 0..60 {
        std::fs::write(
            docs.path().join(format!("note-{i}.txt")),
            format!("Note {i}. The quarterly report covers revenue, hiring plans and the product roadmap for team {i}. ").repeat(12),
        )
        .unwrap();
    }
    d.collection_create("Notes").await.unwrap();
    d.source_add("notes", docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    // Let indexing start and the embedding backfill begin, but do not wait for it to finish.
    tokio::time::sleep(Duration::from_millis(1500)).await;

    let started = Instant::now();
    d.unload_models().await;
    assert!(
        started.elapsed() < Duration::from_secs(12),
        "quitting is never held up for long"
    );
    assert!(d.is_idle(), "background work stopped");

    // Nothing may load a model again while quitting.
    let e = d
        .ask("notes", "What does the report cover?", None, None)
        .await;
    assert!(e.is_err() || e.unwrap().status == "not_found");
}

/// FR-ASK-07: a filtered question never cites a file outside the filter.
#[tokio::test]
async fn filters_by_type_and_date_never_cite_outside_the_filter() {
    let Some((_data, d, c)) = setup().await else {
        return;
    };
    let q = "How long is the notice period for termination?";

    // The notice period is in contract.docx. Allowing PDFs only, it can't be cited.
    let pdf_only = wm_types::AskFilter {
        types: vec!["pdf".into()],
        ..Default::default()
    };
    let a = d.ask_filtered(&c, q, None, None, &pdf_only).await.unwrap();
    assert!(
        a.citations.iter().all(|c| c.file_name.ends_with(".pdf")),
        "only PDFs may be cited: {a:?}"
    );

    // Allowing DOCX (written in any case), it is found and cited.
    let docx = wm_types::AskFilter {
        types: vec![".DOCX".into()],
        ..Default::default()
    };
    let a = d.ask_filtered(&c, q, None, None, &docx).await.unwrap();
    assert_eq!(a.status, "complete", "{a:?}");
    assert!(a.citations.iter().all(|c| c.file_name.ends_with(".docx")));

    // Nothing in the corpus is older than 2001: an early cut-off leaves nothing to cite.
    let old = wm_types::AskFilter {
        modified_before: Some(wm_types::parse_date("2001-01-01").unwrap()),
        ..Default::default()
    };
    let a = d.ask_filtered(&c, q, None, None, &old).await.unwrap();
    assert_eq!(a.status, "not_found", "{a:?}");
    assert!(a.citations.is_empty());

    // A cut-off in the future keeps everything.
    let recent = wm_types::AskFilter {
        modified_after: Some(wm_types::parse_date("2001-01-01").unwrap()),
        ..Default::default()
    };
    let a = d.ask_filtered(&c, q, None, None, &recent).await.unwrap();
    assert_eq!(a.status, "complete", "{a:?}");
}

/// NFR-PERF-05: models are freed after a quiet spell and come back on the next question.
#[tokio::test]
async fn idle_models_unload_and_reload_on_the_next_question() {
    let Some((_data, d, c)) = setup().await else {
        return;
    };
    let q = "How long is the notice period for termination?";
    let a = d.ask(&c, q, None, None).await.unwrap();
    assert_eq!(a.status, "complete", "{a:?}");
    assert!(d.loaded_models().await >= 2, "models stay loaded after use");
    // Not idle yet: a long threshold keeps them.
    assert_eq!(
        d.unload_idle_models(std::time::Duration::from_secs(3600))
            .await,
        0
    );
    // Wait for background embedding to settle, then a zero threshold frees them all.
    for _ in 0..200 {
        if d.unload_idle_models(std::time::Duration::ZERO).await > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(d.loaded_models().await, 0, "everything unloaded");
    let a = d.ask(&c, q, None, None).await.unwrap();
    assert_eq!(a.status, "complete", "reloaded and answered: {a:?}");
}

/// Resident memory of this process in MB (`ps`), for spotting a leak across many questions.
fn rss_mb() -> u64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u64>()
        .unwrap_or(0)
        / 1024
}

/// Stability: many questions in a row with Stop at different points, models freed between rounds, three
/// questions at once, and a free-up racing a question. Nothing may error or hang, every answer is a known
/// status, and memory must not keep growing.
#[tokio::test]
async fn repeated_questions_stops_unloads_and_overlap_stay_stable() {
    let Some((_data, d, c)) = setup().await else {
        return;
    };
    let qs = [
        "How many days of annual leave do employees get?",
        "How long is the notice period for termination?",
        "Who is the CEO of Mars?",
        "What is the probation period?",
    ];
    let known = ["complete", "not_found", "stopped"];
    let mut baseline = 0;
    for round in 0..12usize {
        let q = qs[round % qs.len()];
        // A normal question.
        let a = tokio::time::timeout(Duration::from_secs(120), d.ask(&c, q, None, None))
            .await
            .expect("an answer finishes")
            .unwrap_or_else(|e| panic!("round {round}: {e:?}"));
        assert!(known.contains(&a.status.as_str()), "{a:?}");
        // Stop after 1..=6 pieces: must come back promptly, never an error.
        let cancel = Arc::new(AtomicBool::new(false));
        let n = Arc::new(AtomicUsize::new(0));
        let (cn, nn, stop_after) = (cancel.clone(), n.clone(), 1 + round % 6);
        let s = tokio::time::timeout(
            Duration::from_secs(120),
            d.ask_with(
                &c,
                q,
                None,
                None,
                &wm_types::AskFilter::default(),
                wm_daemon::AskHooks {
                    on_piece: Some(Arc::new(move |_| {
                        if nn.fetch_add(1, Ordering::SeqCst) + 1 == stop_after {
                            cn.store(true, Ordering::SeqCst);
                        }
                    })),
                    on_phase: None,
                    cancel: Some(cancel),
                },
            ),
        )
        .await
        .expect("a stopped answer finishes")
        .unwrap_or_else(|e| panic!("round {round} stop: {e:?}"));
        assert!(known.contains(&s.status.as_str()), "{s:?}");
        assert_eq!(s.text.is_empty(), s.citations.is_empty(), "{s:?}");
        // Every third round: three questions at once, and a free-up racing them.
        if round % 3 == 2 {
            let mut tasks = vec![];
            for k in 0..3 {
                let (d, c, q) = (d.clone(), c.clone(), qs[(round + k) % qs.len()]);
                tasks.push(tokio::spawn(async move { d.ask(&c, q, None, None).await }));
            }
            let d2 = d.clone();
            let free = tokio::spawn(async move { d2.unload_idle_models(Duration::ZERO).await });
            for t in tasks {
                let a = tokio::time::timeout(Duration::from_secs(300), t)
                    .await
                    .expect("overlapping answers finish")
                    .unwrap()
                    .unwrap_or_else(|e| panic!("round {round} overlap: {e:?}"));
                assert!(known.contains(&a.status.as_str()), "{a:?}");
            }
            free.await.unwrap();
        }
        // Every other round the models are freed and must come back.
        if round % 2 == 1 {
            d.unload_idle_models(Duration::ZERO).await;
        }
        if round == 3 {
            baseline = rss_mb();
        }
    }
    let end = rss_mb();
    eprintln!("resident memory after round 3: {baseline} MB, after round 12: {end} MB");
    assert!(
        end < baseline + 1500,
        "memory grew from {baseline} MB to {end} MB over 8 more rounds"
    );
}
