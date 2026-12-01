//! Keeps the index in step with the files (FR-COL-02..06). One sync at a time; each file's result is
//! committed in a single transaction, so a crash leaves the last committed index intact and the next
//! start picks up whatever is still `queued` (NFR-REL-02).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::sync::Mutex;
use wm_ingest::{Kind, ReadError};
use wm_store::{NewPassage, Store};
use wm_types::{AppResult, Source};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    pub added: u32,
    pub changed: u32,
    pub removed: u32,
    pub unchanged: u32,
    pub failed: u32,
}

pub struct Indexer {
    store: Store,
    /// Syncs never overlap: a second request waits, then finds little left to do.
    lock: Mutex<()>,
    /// Background syncs started and not yet finished (so tests and the UI can wait for "idle").
    running: AtomicUsize,
    /// Called after each background sync (the daemon starts embedding the new passages).
    after_sync: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Indexer {
    pub fn new(store: Store) -> Self {
        Self::with_hook(store, None)
    }

    pub fn with_hook(store: Store, after_sync: Option<Arc<dyn Fn() + Send + Sync>>) -> Self {
        Indexer {
            store,
            lock: Mutex::new(()),
            running: AtomicUsize::new(0),
            after_sync,
        }
    }

    /// Run a sync in the background; asking questions is never blocked by it (FR-COL-06).
    ///
    /// `full` is an explicit re-index: every file is read again, whether or not it looks unchanged, so
    /// failed files get another try and passages are rebuilt (after an app update changed how files are read).
    pub fn spawn(self: &Arc<Self>, source: Source, full: bool) {
        self.running.fetch_add(1, Ordering::SeqCst);
        let me = self.clone();
        tokio::spawn(async move {
            // Errors are stored on the files themselves; a failed sync is retried on the next change.
            let _ = me.sync(&source, full).await;
            if let Some(f) = &me.after_sync {
                f();
            }
            me.running.fetch_sub(1, Ordering::SeqCst);
        });
    }

    pub fn is_idle(&self) -> bool {
        self.running.load(Ordering::SeqCst) == 0
    }

    /// Compare disk and database, queue what changed, drop what is gone, then read the queued files.
    /// `full` re-reads every file (an explicit re-index) instead of only what changed on disk.
    pub async fn sync(&self, source: &Source, full: bool) -> AppResult<Summary> {
        let _one_at_a_time = self.lock.lock().await;
        // The source may have been removed while we waited.
        if self.store.source(&source.id).await.is_err() {
            return Ok(Summary::default());
        }
        let mut sum = Summary::default();
        let root = Path::new(&source.path).to_path_buf();
        if !root.exists() {
            // A disconnected drive or a moved folder must not wipe the index: keep what we have.
            return Ok(sum);
        }
        let recursive = source.recursive;
        let found = {
            let root = root.clone();
            tokio::task::spawn_blocking(move || wm_ingest::scan(&root, recursive))
                .await
                .unwrap_or_default()
        };
        let known: HashMap<String, wm_store::FileRow> = self
            .store
            .file_rows(&source.id)
            .await?
            .into_iter()
            .map(|f| (f.path.clone(), f))
            .collect();

        let mut seen = HashSet::new();
        for f in &found {
            let path = f.path.to_string_lossy().into_owned();
            seen.insert(path.clone());
            let kind = Kind::from_path(&f.path);
            let old = known.get(&path);
            let same = old.is_some_and(|o| o.size == f.size as i64 && o.mtime == f.mtime);
            let settled = !full
                && old.is_some_and(|o| {
                    matches!(o.status.as_str(), "ok" | "needs_ocr" | "unsupported")
                        || o.status == "failed"
                });
            if same && settled {
                sum.unchanged += 1;
                continue;
            }
            let Some(kind) = kind else {
                self.store
                    .queue_file(
                        &source.id,
                        &path,
                        "application/octet-stream",
                        f.size as i64,
                        f.mtime,
                        "unsupported",
                        Some("UNSUPPORTED_TYPE"),
                    )
                    .await?;
                if old.is_none() {
                    sum.added += 1;
                }
                continue;
            };
            // A file that is still queued or indexing from a crash is picked up below without being reset.
            if same && old.is_some_and(|o| o.status == "queued" || o.status == "indexing") {
                continue;
            }
            self.store
                .queue_file(
                    &source.id,
                    &path,
                    kind.mime(),
                    f.size as i64,
                    f.mtime,
                    "queued",
                    None,
                )
                .await?;
            if old.is_some() {
                sum.changed += 1;
            } else {
                sum.added += 1;
            }
        }
        for (path, row) in &known {
            if !seen.contains(path) {
                self.store.delete_file(&row.id).await?;
                sum.removed += 1;
            }
        }

        for row in self.store.queued_files(&source.id).await? {
            if self.read_one(&row, full).await? {
                sum.failed += 1;
            }
        }
        Ok(sum)
    }

    /// Read one queued file and commit the result. Returns true when it failed.
    async fn read_one(&self, row: &wm_store::FileRow, force: bool) -> AppResult<bool> {
        self.store
            .set_file_status(&row.id, "indexing", None)
            .await?;
        let path = std::path::PathBuf::from(&row.path);
        let old_sha = row.sha256.clone();
        // A forced read never takes the "same hash, keep the passages" shortcut.
        let had_passages = !force && self.store.passage_count(&row.id).await? > 0;
        let result = tokio::task::spawn_blocking(move || read_file(&path, &old_sha, had_passages))
            .await
            .map_err(|e| wm_types::AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
        match result {
            Read::SameContent => {
                // Only the timestamp changed: keep the passages, just mark it up to date again.
                self.store.set_file_status(&row.id, "ok", None).await?;
                Ok(false)
            }
            Read::Done {
                sha,
                status,
                pages,
                passages,
            } => {
                self.store
                    .commit_file(&row.id, &sha, status, None, pages, &passages)
                    .await?;
                Ok(false)
            }
            Read::Failed(e) => {
                self.store
                    .set_file_status(&row.id, "failed", Some(e.code))
                    .await?;
                Ok(true)
            }
        }
    }
}

enum Read {
    SameContent,
    Done {
        sha: String,
        status: &'static str,
        pages: Option<u32>,
        passages: Vec<NewPassage>,
    },
    Failed(ReadError),
}

/// Blocking: hash, parse and chunk one file.
fn read_file(path: &Path, old_sha: &str, had_passages: bool) -> Read {
    let sha = match wm_ingest::hash_file(path) {
        Ok(s) => s,
        Err(e) => {
            let code = if e.kind() == std::io::ErrorKind::PermissionDenied {
                wm_ingest::FILE_LOCKED
            } else {
                wm_ingest::PARSE_FAILED
            };
            return Read::Failed(ReadError::new(code, e.to_string()));
        }
    };
    if had_passages && sha == old_sha {
        return Read::SameContent;
    }
    let Some(kind) = Kind::from_path(path) else {
        return Read::Failed(ReadError::new("UNSUPPORTED_TYPE", "unsupported"));
    };
    let parsed = match wm_ingest::parse(path, kind) {
        Ok(p) => p,
        Err(e) => return Read::Failed(e),
    };
    let status = if parsed.is_empty() && parsed.pages_without_text > 0 {
        "needs_ocr"
    } else {
        "ok"
    };
    let passages = wm_ingest::chunk(&parsed.blocks, wm_ingest::ChunkOptions::default())
        .into_iter()
        .map(|c| NewPassage {
            text: c.text,
            page: c.page,
            section: c.section,
            char_start: c.char_start,
            char_end: c.char_end,
            token_count: c.token_count,
        })
        .collect();
    Read::Done {
        sha,
        status,
        pages: parsed.pages,
        passages,
    }
}
