//! Model downloads and the installed-model list (FR-MOD-02, FR-MOD-03, FR-ONB-04).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use url::Url;
use wm_models::{CatalogEntry, DownloadOutcome};
use wm_store::Store;
use wm_types::{AppError, AppResult, ErrorCode, Fit, InstalledModel};

struct Active {
    cancel: Arc<AtomicBool>,
    downloaded: Arc<AtomicU64>,
}

pub struct Models {
    pub dir: PathBuf,
    entries: Vec<CatalogEntry>,
    /// Replaces `https://huggingface.co` (tests point it at a local server; the app never sets it).
    base: Option<Url>,
    active: Mutex<HashMap<String, Active>>,
}

impl Models {
    pub fn new(dir: PathBuf, entries: Option<Vec<CatalogEntry>>, base: Option<Url>) -> Models {
        Models {
            dir,
            entries: entries.unwrap_or_else(wm_models::catalog),
            base,
            active: Mutex::new(HashMap::new()),
        }
    }

    pub fn entry(&self, id: &str) -> AppResult<&CatalogEntry> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, format!("model {id}")))
    }

    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }

    pub fn is_idle(&self) -> bool {
        self.active.lock().expect("models").is_empty()
    }

    fn url_for(&self, e: &CatalogEntry) -> AppResult<Url> {
        let base = self
            .base
            .as_ref()
            .map(Url::as_str)
            .unwrap_or("https://huggingface.co");
        Url::parse(&format!(
            "{}/{}/resolve/{}/{}",
            base.trim_end_matches('/'),
            e.repo,
            e.revision,
            e.file
        ))
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))
    }

    fn file_name(e: &CatalogEntry) -> String {
        format!("{}.gguf", e.id)
    }

    /// Start (or resume) a download in the background. Refuses models that can't fit this Mac.
    pub fn start(
        self: &Arc<Self>,
        store: Store,
        id: &str,
        fit: Fit,
        network_allowed: bool,
        free_disk: Option<u64>,
        after_ready: Arc<dyn Fn() + Send + Sync>,
    ) -> AppResult<()> {
        let e = self.entry(id)?.clone();
        if fit == Fit::WontFit {
            return Err(AppError::new(
                ErrorCode::ModelOom,
                "does not fit this Mac's memory",
            ));
        }
        if e.sha256.len() != 64 {
            return Err(AppError::new(
                ErrorCode::ModelChecksum,
                "catalog entry is not pinned",
            ));
        }
        let url = self.url_for(&e)?;
        wm_models::net::check(&url, network_allowed)?;
        let (cancel, downloaded) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(0)),
        );
        {
            let mut a = self.active.lock().expect("models");
            if a.contains_key(id) {
                return Ok(());
            }
            a.insert(
                id.to_owned(),
                Active {
                    cancel: cancel.clone(),
                    downloaded: downloaded.clone(),
                },
            );
        }
        let me = self.clone();
        tokio::spawn(async move {
            let _ = store
                .upsert_model(&e.id, e.role, e.size_bytes, &e.sha256, "downloading")
                .await;
            let src = wm_models::Source {
                url,
                sha256: e.sha256.clone(),
                size_bytes: e.size_bytes,
            };
            let client = wm_models::net::client(network_allowed);
            let dl = downloaded.clone();
            let res = wm_models::download(
                &client,
                network_allowed,
                &src,
                wm_models::Dest {
                    dir: &me.dir,
                    file_name: &Self::file_name(&e),
                    free_disk,
                },
                &cancel,
                move |p| dl.store(p.downloaded, Ordering::Relaxed),
            )
            .await;
            let _ = match res {
                Ok(DownloadOutcome::Done(path)) => {
                    let r = store
                        .set_model_status(&e.id, "ready", path.to_str(), None)
                        .await;
                    after_ready();
                    r
                }
                Ok(DownloadOutcome::Paused) => {
                    store.set_model_status(&e.id, "paused", None, None).await
                }
                Err(err) => {
                    store
                        .set_model_status(&e.id, "failed", None, Some(&err.code.as_str()))
                        .await
                }
            };
            me.active.lock().expect("models").remove(&e.id);
        });
        Ok(())
    }

    pub fn pause(&self, id: &str) {
        if let Some(a) = self.active.lock().expect("models").get(id) {
            a.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Stop any download of `id`, then delete its files. The files are ours (never the user's documents).
    pub async fn remove_files(&self, id: &str) -> AppResult<()> {
        self.pause(id);
        for _ in 0..100 {
            if !self.active.lock().expect("models").contains_key(id) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let e = self.entry(id)?;
        let f = self.dir.join(Self::file_name(e));
        for p in [f.clone(), f.with_extension("gguf.part")] {
            match std::fs::remove_file(&p) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(AppError::new(ErrorCode::Internal, e.to_string())),
            }
        }
        Ok(())
    }

    /// Installed models with live progress.
    pub async fn list(&self, store: &Store) -> AppResult<Vec<InstalledModel>> {
        let rows = store.list_models().await?;
        let mut out = vec![];
        for r in rows {
            let live = self
                .active
                .lock()
                .expect("models")
                .get(&r.id)
                .map(|a| a.downloaded.load(Ordering::Relaxed));
            let downloaded = match (live, r.status.as_str()) {
                (Some(n), _) => n,
                (None, "ready" | "loaded") => r.size_bytes,
                _ => self
                    .entry(&r.id)
                    .ok()
                    .and_then(|e| {
                        std::fs::metadata(self.dir.join(format!("{}.part", Self::file_name(e))))
                            .ok()
                    })
                    .map(|m| m.len())
                    .unwrap_or(0),
            };
            out.push(InstalledModel {
                id: r.id,
                role: r.role,
                engine: r.engine,
                status: r.status,
                size_bytes: r.size_bytes,
                downloaded_bytes: downloaded,
                error_code: r.error_code,
            });
        }
        Ok(out)
    }
}
