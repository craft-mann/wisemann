//! M2 done criteria: FR-COL-01..07 against a real database and a copy of the fixture corpus.

use std::path::{Path, PathBuf};
use std::time::Duration;

use wm_core::Backend;
use wm_daemon::{Daemon, Indexer, Options};
use wm_store::Store;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/docs")
}

fn copy_corpus(to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(fixtures()).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
    }
}

async fn daemon(data: &Path, debounce_ms: u64) -> std::sync::Arc<Daemon> {
    Daemon::open_with(
        data,
        Options {
            watch_debounce: Duration::from_millis(debounce_ms),
            dev_auto_approve: false,
            ..Options::default()
        },
    )
    .await
    .unwrap()
}

async fn idle(d: &Daemon) {
    for _ in 0..400 {
        tokio::time::sleep(Duration::from_millis(25)).await;
        if d.is_idle() {
            return;
        }
    }
    panic!("indexing did not finish");
}

fn sha(p: &Path) -> String {
    wm_ingest::hash_file(p).unwrap()
}

#[tokio::test]
async fn the_corpus_indexes_with_locations_and_statuses() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    copy_corpus(docs.path());
    let d = daemon(data.path(), 2000).await;
    let c = d.collection_create("Work").await.unwrap();
    d.source_add("work", docs.path().to_str().unwrap(), true)
        .await
        .unwrap(); // by name, case-insensitive
    idle(&d).await;

    let files = d.collection_files(&c.id, None).await.unwrap();
    let by = |name: &str| files.iter().find(|f| f.path.ends_with(name)).unwrap();
    assert_eq!(by("handbook.pdf").status, "ok");
    assert_eq!(by("handbook.pdf").pages, Some(2));
    // Blank scanned pages: recognised (and found empty) where Vision exists, flagged otherwise (FR-COL-05, FR-COL-08).
    let ocr = wm_ocr_apple::available();
    assert_eq!(
        by("scan.pdf").status,
        if ocr { "ok" } else { "needs_ocr" },
        "FR-COL-05"
    );
    // A picture that cannot be read is skipped with a reason; the rest of the collection still indexed.
    assert_eq!(by("broken.png").status, "needs_ocr", "FR-COL-08");
    if ocr {
        assert_eq!(by("broken.png").error_code.as_deref(), Some("OCR_FAILED"));
    }
    assert_eq!(by("drawing.gif").status, "unsupported");
    assert_eq!(
        by("drawing.gif").error_code.as_deref(),
        Some("UNSUPPORTED_TYPE")
    );
    for ok in [
        "contract.docx",
        "roadmap.pptx",
        "budget.xlsx",
        "notes.md",
        "readme.txt",
        "policy.html",
        "kickoff.eml",
        "memo.rtf",
        "minutes.odt",
        "staff.csv",
        "guide.epub",
    ] {
        assert_eq!(by(ok).status, "ok", "{ok}");
        assert!(by(ok).passages > 0, "{ok} has passages");
    }

    // Locations survive into the database.
    let p = d.store().passages_of(&by("handbook.pdf").id).await.unwrap();
    assert!(p
        .iter()
        .any(|(page, _, t)| *page == Some(2) && t.contains("Remote")));
    let p = d
        .store()
        .passages_of(&by("contract.docx").id)
        .await
        .unwrap();
    assert!(p
        .iter()
        .any(|(_, s, t)| s.as_deref() == Some("Liability") && t.contains("twelve")));

    // FR-COL-07: the numbers match the database.
    let s = &d.collection_list().await.unwrap()[0].stats;
    assert_eq!((s.sources, s.files, s.pending), (1, 15, 0));
    assert_eq!(
        (s.needs_ocr, s.unsupported, s.failed),
        (if ocr { 1 } else { 2 }, 1, 0)
    );
    assert_eq!(s.types["pdf"], 2);
    assert!(s.passages >= 9 && s.last_indexed.is_some());
}

#[tokio::test]
async fn a_changed_file_is_the_only_one_re_read() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    copy_corpus(docs.path());
    let store = Store::open(&data.path().join("wisemann.db")).await.unwrap();
    let indexer = Indexer::new(store.clone());
    let c = store.create_collection("A", "m").await.unwrap();
    let src = store
        .add_source(&c.id, docs.path().to_str().unwrap(), "folder", true)
        .await
        .unwrap();
    let first = indexer.sync(&src, false).await.unwrap();
    assert_eq!(first.added, 15);

    let again = indexer.sync(&src, false).await.unwrap();
    assert_eq!(
        (again.added, again.changed, again.removed),
        (0, 0, 0),
        "nothing to do"
    );
    assert_eq!(again.unchanged, 15);

    // Edit one file, delete another, add a third.
    std::fs::write(
        docs.path().join("readme.txt"),
        "The office now opens at eight.\n",
    )
    .unwrap();
    std::fs::remove_file(docs.path().join("notes.md")).unwrap();
    std::fs::write(docs.path().join("new.txt"), "A brand new file.\n").unwrap();
    let s = indexer.sync(&src, false).await.unwrap();
    assert_eq!(
        (s.added, s.changed, s.removed, s.unchanged),
        (1, 1, 1, 13),
        "FR-COL-04"
    );

    let files = store.list_files(&c.id, None).await.unwrap();
    assert!(
        files.iter().all(|f| !f.path.ends_with("notes.md")),
        "removed file left the index"
    );
    let readme = files
        .iter()
        .find(|f| f.path.ends_with("readme.txt"))
        .unwrap();
    let p = store.passages_of(&readme.id).await.unwrap();
    assert!(
        p.iter().any(|x| x.2.contains("opens at eight"))
            && !p.iter().any(|x| x.2.contains("reception"))
    );
}

#[tokio::test]
async fn touching_a_file_without_changing_it_keeps_its_passages() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(docs.path().join("a.txt"), "Hello there.\n").unwrap();
    let store = Store::open(&data.path().join("wisemann.db")).await.unwrap();
    let indexer = Indexer::new(store.clone());
    let c = store.create_collection("A", "m").await.unwrap();
    let src = store
        .add_source(&c.id, docs.path().to_str().unwrap(), "folder", true)
        .await
        .unwrap();
    indexer.sync(&src, false).await.unwrap();
    let before = store.list_files(&c.id, None).await.unwrap();
    // Same bytes, new mtime.
    let content = std::fs::read(docs.path().join("a.txt")).unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    std::fs::write(docs.path().join("a.txt"), content).unwrap();
    let s = indexer.sync(&src, false).await.unwrap();
    assert_eq!(s.changed, 1);
    let after = store.list_files(&c.id, None).await.unwrap();
    assert_eq!((before[0].passages, after[0].passages), (1, 1));
    assert_eq!(after[0].status, "ok");
    assert_eq!(
        before[0].indexed_at, after[0].indexed_at,
        "not re-indexed: same hash"
    );
}

#[tokio::test]
async fn deleting_a_collection_never_touches_the_users_files() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    copy_corpus(docs.path());
    let before: Vec<_> = std::fs::read_dir(docs.path())
        .unwrap()
        .map(|e| sha(&e.unwrap().path()))
        .collect();
    let d = daemon(data.path(), 2000).await;
    let c = d.collection_create("Temp").await.unwrap();
    d.source_add(&c.id, docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    idle(&d).await;
    d.collection_delete("temp").await.unwrap();
    assert!(d.collection_list().await.unwrap().is_empty());
    assert!(d.source_list(None).await.unwrap().is_empty());
    let n: i64 = d
        .store()
        .run(|c| {
            c.query_row(
                "SELECT (SELECT COUNT(*) FROM file) + (SELECT COUNT(*) FROM passage)",
                [],
                |r| r.get(0),
            )
        })
        .await
        .unwrap();
    assert_eq!(n, 0, "index is gone");
    let after: Vec<_> = std::fs::read_dir(docs.path())
        .unwrap()
        .map(|e| sha(&e.unwrap().path()))
        .collect();
    assert_eq!(before, after, "FR-COL-01: files untouched (checksum)");
}

#[tokio::test]
async fn names_are_unique_paths_must_exist_and_removed_sources_leave_no_files() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(docs.path().join("a.txt"), "x y z\n").unwrap();
    let d = daemon(data.path(), 2000).await;
    d.collection_create("One").await.unwrap();
    assert_eq!(
        d.collection_create("one").await.unwrap_err().code,
        wm_types::ErrorCode::InvalidInput
    );
    assert_eq!(
        d.collection_create("  ").await.unwrap_err().code,
        wm_types::ErrorCode::InvalidInput
    );
    assert_eq!(
        d.source_add("one", "/no/such/dir", true)
            .await
            .unwrap_err()
            .code,
        wm_types::ErrorCode::NotFound
    );
    assert_eq!(
        d.source_add("missing", docs.path().to_str().unwrap(), true)
            .await
            .unwrap_err()
            .code,
        wm_types::ErrorCode::NotFound
    );
    let s = d
        .source_add("one", docs.path().join("a.txt").to_str().unwrap(), true)
        .await
        .unwrap();
    assert_eq!(s.kind, "file", "FR-COL-02: single files too");
    assert_eq!(
        d.source_add("one", docs.path().join("a.txt").to_str().unwrap(), true)
            .await
            .unwrap_err()
            .code,
        wm_types::ErrorCode::InvalidInput
    );
    idle(&d).await;
    assert_eq!(d.collection_files("one", None).await.unwrap().len(), 1);
    d.source_remove(&s.id).await.unwrap();
    assert!(d.collection_files("one", None).await.unwrap().is_empty());
    d.collection_rename("one", "Two").await.unwrap();
    assert_eq!(d.collection_list().await.unwrap()[0].name, "Two");
}

#[tokio::test]
async fn the_watcher_picks_up_edits_and_a_restart_resumes() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(docs.path().join("a.txt"), "first version\n").unwrap();
    let d = daemon(data.path(), 200).await;
    let c = d.collection_create("W").await.unwrap();
    d.source_add(&c.id, docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    idle(&d).await;
    std::fs::write(docs.path().join("b.txt"), "second file appears\n").unwrap();
    let mut seen = false;
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if d.collection_files(&c.id, Some("ok")).await.unwrap().len() == 2 {
            seen = true;
            break;
        }
    }
    assert!(seen, "FSEvents + debounce indexed the new file");
    drop(d);

    // A restart: files changed while the app was closed are found at start.
    std::fs::write(docs.path().join("c.txt"), "added while closed\n").unwrap();
    let d = daemon(data.path(), 200).await;
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if d.collection_files(&c.id, Some("ok")).await.unwrap().len() == 3 {
            return;
        }
    }
    panic!("restart did not resume");
}

#[tokio::test]
async fn an_unreachable_folder_does_not_wipe_the_index() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(docs.path().join("a.txt"), "keep me\n").unwrap();
    let store = Store::open(&data.path().join("wisemann.db")).await.unwrap();
    let indexer = Indexer::new(store.clone());
    let c = store.create_collection("A", "m").await.unwrap();
    let path = docs.path().to_str().unwrap().to_owned();
    let src = store
        .add_source(&c.id, &path, "folder", true)
        .await
        .unwrap();
    indexer.sync(&src, false).await.unwrap();
    drop(docs); // the folder disappears (a drive is unplugged)
    let s = indexer.sync(&src, false).await.unwrap();
    assert_eq!(s.removed, 0);
    assert_eq!(store.list_files(&c.id, None).await.unwrap().len(), 1);
}

/// "Re-index all" must re-read every file, including ones that look unchanged: it is how stored passages
/// get rebuilt after the app changes how files are read. (It used to skip everything that was already ok.)
#[tokio::test]
async fn reindex_rereads_every_file_even_when_nothing_changed() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    copy_corpus(docs.path());
    let d = daemon(data.path(), 2000).await;
    let c = d.collection_create("Work").await.unwrap();
    d.source_add("work", docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    idle(&d).await;

    let files = d.collection_files(&c.id, Some("ok")).await.unwrap();
    let file = files
        .iter()
        .find(|f| f.path.ends_with("handbook.pdf"))
        .unwrap()
        .clone();
    let good = d.store().passages_of(&file.id).await.unwrap();
    assert!(!good.is_empty());

    // Stored passages go stale (as after a parser change); the file on disk is untouched.
    let id = file.id.clone();
    d.store()
        .run(move |conn| conn.execute("UPDATE passage SET text = 'STALE' WHERE file_id = ?", [id]))
        .await
        .unwrap();
    assert_eq!(d.store().passages_of(&file.id).await.unwrap()[0].2, "STALE");

    // A plain rescan sees nothing changed and leaves it alone...
    d.collection_files(&c.id, None).await.unwrap();
    // ...but an explicit re-index rebuilds it.
    d.collection_reindex(&c.id).await.unwrap();
    idle(&d).await;
    let after = d.store().passages_of(&file.id).await.unwrap();
    assert_eq!(after, good, "passages were rebuilt from the file");
}

/// FR-SET-04: "delete all indexes and history" removes every collection, index, vector ledger entry and
/// saved conversation, and never touches the user's own files.
#[tokio::test]
async fn deleting_everything_clears_the_index_and_history_but_never_the_users_files() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    copy_corpus(docs.path());
    let before: Vec<(String, String)> = std::fs::read_dir(docs.path())
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                sha(&p),
            )
        })
        .collect();
    let d = daemon(data.path(), 2000).await;
    let c = d.collection_create("Work").await.unwrap();
    d.source_add("work", docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    idle(&d).await;
    let t = d
        .store()
        .create_thread(&c.id, "What is the leave policy?")
        .await
        .unwrap();
    d.store()
        .add_message(
            &t,
            "user",
            "What is the leave policy?",
            "complete",
            None,
            None,
        )
        .await
        .unwrap();
    assert!(!d.collection_files(&c.id, None).await.unwrap().is_empty());
    assert_eq!(d.thread_list(None, None, 10).await.unwrap().len(), 1);

    d.data_wipe().await.unwrap();

    assert!(d.collection_list().await.unwrap().is_empty());
    assert!(d.thread_list(None, None, 10).await.unwrap().is_empty());
    assert_eq!(d.store().vector_count("bge-m3-q8_0").await.unwrap(), 0);
    let after: Vec<(String, String)> = std::fs::read_dir(docs.path())
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                sha(&p),
            )
        })
        .collect();
    let (mut a, mut b) = (before, after);
    a.sort();
    b.sort();
    assert_eq!(a, b, "the user's files are untouched");
}

/// Strict citations are a per-collection switch (FR-ASK-04): turning it off sticks, and only that collection changes.
#[tokio::test]
async fn strict_citations_are_per_collection() {
    let data = tempfile::tempdir().unwrap();
    let d = daemon(data.path(), 2000).await;
    d.collection_create("A").await.unwrap();
    d.collection_create("B").await.unwrap();
    d.collection_strict("a", false).await.unwrap();
    let list = d.collection_list().await.unwrap();
    let strict = |name: &str| {
        list.iter()
            .find(|c| c.name == name)
            .unwrap()
            .strict_citations
    };
    assert!(!strict("A") && strict("B"));
    d.collection_strict("A", true).await.unwrap();
    assert!(d
        .collection_list()
        .await
        .unwrap()
        .iter()
        .all(|c| c.strict_citations));
    assert_eq!(
        d.collection_strict("nope", true).await.unwrap_err().code,
        wm_types::ErrorCode::NotFound
    );
}

/// NFR-REL-02: a crash while indexing never damages what was already committed, and the restart finishes the job.
/// A crash leaves a file marked `indexing` (the commit of its passages is one transaction, so it either
/// happened or it did not). We recreate that state on disk and restart.
#[tokio::test]
async fn a_crash_mid_indexing_keeps_the_index_intact_and_the_restart_finishes() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(docs.path().join("done.txt"), "committed before the crash\n").unwrap();
    std::fs::write(
        docs.path().join("half.txt"),
        "was being indexed during the crash\n",
    )
    .unwrap();
    let d = daemon(data.path(), 2000).await;
    let c = d.collection_create("Crash").await.unwrap();
    d.source_add(&c.id, docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    idle(&d).await;
    drop(d);

    // The crash: one file is left half way, with nothing of it committed.
    {
        let db = rusqlite::Connection::open(data.path().join("wisemann.db")).unwrap();
        db.execute(
            "DELETE FROM passage WHERE file_id IN (SELECT id FROM file WHERE path LIKE '%half.txt')",
            [],
        )
        .unwrap();
        db.execute(
            "UPDATE file SET status = 'indexing' WHERE path LIKE '%half.txt'",
            [],
        )
        .unwrap();
        let ok: String = db
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ok, "ok");
    }

    let d = daemon(data.path(), 2000).await;
    idle(&d).await;
    let files = d.collection_files(&c.id, None).await.unwrap();
    assert_eq!(files.len(), 2);
    assert!(
        files.iter().all(|f| f.status == "ok"),
        "restart finished the half-indexed file: {files:?}"
    );
    // Both files have their passages again, read straight from the database.
    drop(d);
    let db = rusqlite::Connection::open(data.path().join("wisemann.db")).unwrap();
    for name in ["half.txt", "done.txt"] {
        let n: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM passage p JOIN file f ON f.id = p.file_id WHERE f.path LIKE ?",
                [format!("%{name}")],
                |r| r.get(0),
            )
            .unwrap();
        assert!(n > 0, "{name} has passages after the restart");
    }
}

/// The viewer and `document_view` need, from a cited passage id, the file, its page and the passage text.
#[tokio::test]
async fn document_view_says_where_a_passage_is_and_whether_the_file_is_still_there() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    copy_corpus(docs.path());
    let d = daemon(data.path(), 2000).await;
    let c = d.collection_create("Work").await.unwrap();
    d.source_add("work", docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    idle(&d).await;
    let files = d.collection_files(&c.id, None).await.unwrap();
    let file = files
        .iter()
        .find(|f| f.path.ends_with("handbook.pdf"))
        .unwrap()
        .clone();
    let fid = file.id.clone();
    let pid: String = d
        .store()
        .run(move |conn| {
            conn.query_row(
                "SELECT id FROM passage WHERE file_id = ? AND page = 2 AND text LIKE '%Remote%'",
                [fid],
                |r| r.get(0),
            )
        })
        .await
        .unwrap();

    let v = d.document_view(&pid).await.unwrap();
    assert_eq!(
        (v.kind.as_str(), v.file_name.as_str()),
        ("pdf", "handbook.pdf")
    );
    assert_eq!((v.page, v.pages), (Some(2), Some(2)));
    assert!(v.text.contains("Remote") && v.file_exists);

    std::fs::remove_file(&file.path).unwrap();
    assert!(!d.document_view(&pid).await.unwrap().file_exists);

    let e = d.document_view("no-such-passage").await.unwrap_err();
    assert_eq!(e.code, wm_types::ErrorCode::NotFound);
}

/// The viewer's whole-file view of a non-PDF file: every block of the file, and the cited passage's place in it
/// (the text at the offsets is the passage). A file changed since indexing gives no blocks, because the offsets
/// would point at other words.
#[tokio::test]
async fn document_text_gives_the_whole_file_and_where_the_passage_is() {
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    copy_corpus(docs.path());
    let d = daemon(data.path(), 2000).await;
    let c = d.collection_create("Work").await.unwrap();
    d.source_add("work", docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    idle(&d).await;
    let files = d.collection_files(&c.id, None).await.unwrap();
    let file = files
        .iter()
        .find(|f| f.path.ends_with("notes.md"))
        .unwrap()
        .clone();
    let fid = file.id.clone();
    let (pid, text): (String, String) = d
        .store()
        .run(move |conn| {
            conn.query_row(
                "SELECT id, text FROM passage WHERE file_id = ? ORDER BY char_start DESC LIMIT 1",
                [fid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
        .await
        .unwrap();

    let t = d.document_text(&pid).await.unwrap();
    assert!(!t.changed && !t.blocks.is_empty());
    let whole: String = t
        .blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    let marked: String = whole
        .chars()
        .skip(t.mark_start)
        .take(t.mark_end - t.mark_start)
        .collect();
    let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(squash(&marked), squash(&text));

    std::fs::write(&file.path, "something else entirely").unwrap();
    let t = d.document_text(&pid).await.unwrap();
    assert!(t.changed && t.blocks.is_empty());

    let e = d.document_text("no-such-passage").await.unwrap_err();
    assert_eq!(e.code, wm_types::ErrorCode::NotFound);
}

/// FR-COL-08: scanned pages and photos are recognised, chunked like any text, marked `recognised`, and the
/// text documents of the same folder are not held back.
#[tokio::test]
async fn scans_and_photos_are_recognised_and_marked() {
    if !wm_ocr_apple::available() {
        return;
    }
    let (data, docs) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    copy_corpus(docs.path());
    let scans = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/scans");
    for n in ["photo-en.jpg", "photo-vi.jpg", "scan-vi.pdf"] {
        std::fs::copy(scans.join(n), docs.path().join(n)).unwrap();
    }
    let d = daemon(data.path(), 2000).await;
    let c = d.collection_create("Work").await.unwrap();
    d.source_add("work", docs.path().to_str().unwrap(), true)
        .await
        .unwrap();
    idle(&d).await;
    let files = d.collection_files(&c.id, None).await.unwrap();
    let by = |name: &str| files.iter().find(|f| f.path.ends_with(name)).unwrap();
    for n in ["photo-en.jpg", "photo-vi.jpg", "scan-vi.pdf"] {
        assert_eq!(by(n).status, "ok", "{n}");
        assert!(by(n).passages > 0, "{n} has passages");
    }
    let text_of = |id: String| {
        let d = &d;
        async move {
            d.store()
                .passages_of(&id)
                .await
                .unwrap()
                .into_iter()
                .map(|(_, _, t)| t)
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        }
    };
    assert!(text_of(by("photo-en.jpg").id.clone())
        .await
        .contains("two tablets in 24 hours"));
    assert!(text_of(by("scan-vi.pdf").id.clone())
        .await
        .contains("18.500.000 đồng"));

    // The passages carry the mark, with the page of the scan; a text file's do not.
    let scan = d.store().passages_of(&by("scan-vi.pdf").id).await.unwrap();
    assert!(scan.iter().all(|(page, _, _)| *page == Some(1)));
    let refs = d
        .store()
        .passage_refs(&[first_passage_id(&d, &by("scan-vi.pdf").id).await])
        .await
        .unwrap();
    assert!(refs[0].recognised);
    let refs = d
        .store()
        .passage_refs(&[first_passage_id(&d, &by("notes.md").id).await])
        .await
        .unwrap();
    assert!(!refs[0].recognised);

    // The viewer's and the agents' view of a cited passage says so too.
    let view = d
        .document_view(&first_passage_id(&d, &by("photo-vi.jpg").id).await)
        .await
        .unwrap();
    assert!(view.recognised && view.kind == "jpg");
}

async fn first_passage_id(d: &Daemon, file_id: &str) -> String {
    d.store().passage_ids_of(file_id).await.unwrap().remove(0)
}
