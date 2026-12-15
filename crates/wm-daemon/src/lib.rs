//! The one owner of data and models. M1 adds the store, typed settings, agent clients and the
//! confirmation queue behind the `Backend` trait; later milestones add ingestion, models and answers.

mod ask;
mod compare;
mod confirm;
mod engines;
mod index;
mod models;
mod watch;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use wm_core::{ActionDef, Backend};
use wm_ipc::Peer;
use wm_store::{ClientKey, SettingsFile, Store};
use wm_types::{
    ActivityEntry, AgentClient, AgentStatus, Answer, AppError, AppResult, AskFilter, CatalogModel,
    Collection, Comparison, Confirmation, ErrorCode, FileInfo, InstalledModel, Origin, Settings,
    Source, SystemInfo, Thread, ThreadSummary, UpdateStatus,
};

pub use ask::Hooks as AskHooks;
pub use confirm::Confirmations;
pub use engines::Engines;
pub use index::{Indexer, Summary};

pub struct Options {
    /// How long a Confirm-tier call waits for the user (FR-AGT-07: 5 minutes).
    pub confirm_timeout: Duration,
    /// Development only: approve every new client and every confirmation. Honoured in debug builds
    /// when `WISEMANN_DEV_AUTO_APPROVE=1`; release builds ignore it.
    pub dev_auto_approve: bool,
    /// Quiet time after a file change before the source is re-read (FR-COL-04: 2 s).
    pub watch_debounce: Duration,
    /// Tests only: a smaller catalog and a local server standing in for Hugging Face.
    pub catalog: Option<Vec<wm_models::CatalogEntry>>,
    pub model_base_url: Option<url::Url>,
    /// Tests only: a local server standing in for the GitHub releases API (FR-SET-08).
    pub update_url: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            confirm_timeout: Duration::from_secs(300),
            dev_auto_approve: cfg!(debug_assertions)
                && std::env::var("WISEMANN_DEV_AUTO_APPROVE").is_ok_and(|v| v == "1"),
            watch_debounce: Duration::from_secs(2),
            catalog: None,
            model_base_url: None,
            update_url: None,
        }
    }
}

pub struct Daemon {
    data_dir: PathBuf,
    store: Store,
    settings: SettingsFile,
    confirmations: Confirmations,
    dev_auto_approve: bool,
    indexer: Arc<Indexer>,
    watches: watch::Watches,
    models: Arc<models::Models>,
    engines: Arc<engines::Engines>,
    update_url: Option<String>,
    /// Serialises the update check so two screens asking at once make one request.
    update_lock: tokio::sync::Mutex<()>,
}

impl Daemon {
    /// Context length each catalog model runs with: (model id, tokens).
    async fn context_table(&self) -> AppResult<Vec<(String, u32)>> {
        Ok(self
            .catalog_list()
            .await?
            .into_iter()
            .map(|m| (m.id, m.context_tokens))
            .collect())
    }

    /// The model a call should use: the one it names, else the one the user chose in Models if it is still
    /// installed, else `None` (the engine's own default).
    async fn chosen_model(&self, named: Option<&str>) -> AppResult<Option<String>> {
        if let Some(id) = named {
            return Ok(Some(id.to_owned()));
        }
        let Some(id) = self.settings.load().answer_model else {
            return Ok(None);
        };
        let installed = self.store.list_models().await?;
        Ok(installed
            .iter()
            .any(|m| m.id == id && (m.status == "ready" || m.status == "loaded"))
            .then_some(id))
    }

    /// Unload every model. The app calls this as it quits, before the process exits (see
    /// [`Engines::unload_all`]).
    /// Free models idle for `after` (see `Engines::unload_idle`); returns how many were freed.
    pub async fn unload_idle_models(&self, after: std::time::Duration) -> usize {
        self.engines.unload_idle(after).await
    }

    /// Models in memory right now.
    pub async fn loaded_models(&self) -> usize {
        self.engines.loaded_count().await
    }

    pub async fn unload_models(&self) {
        self.engines.unload_all().await;
    }

    /// `ask` with hooks to watch the draft stream and to stop it (the desktop app uses these; the CLI and
    /// MCP get the finished, verified answer from `ask`).
    pub async fn ask_with(
        &self,
        collection: &str,
        question: &str,
        thread: Option<&str>,
        model: Option<&str>,
        filter: &AskFilter,
        hooks: ask::Hooks,
    ) -> AppResult<Answer> {
        let table = self.context_table().await?;
        let ctx = move |id: &str| table.iter().find(|m| m.0 == id).map_or(4096, |m| m.1);
        let settings = self.settings.load();
        let chosen = self.chosen_model(model).await?;
        let model = chosen.as_deref();
        ask::ask(
            &self.store,
            &self.engines,
            ctx,
            ask::Request {
                collection,
                question,
                thread,
                model,
                filter,
            },
            settings.strict_default,
            settings.careful,
            hooks,
        )
        .await
    }
}

impl Daemon {
    pub async fn open(data_dir: impl Into<PathBuf>) -> AppResult<Arc<Daemon>> {
        Self::open_with(data_dir, Options::default()).await
    }

    pub async fn open_with(data_dir: impl Into<PathBuf>, opts: Options) -> AppResult<Arc<Daemon>> {
        let data_dir = data_dir.into();
        let store = Store::open(&data_dir.join("wisemann.db")).await?;
        store.prune_activity().await?;
        store.pause_stale_downloads().await?;
        if opts.dev_auto_approve {
            eprintln!("wm-daemon: DEV AUTO-APPROVE is on (debug build): every client and confirmation is allowed");
        }
        let vectors = wm_retrieve::VectorIndex::open(&data_dir.join("vectors")).await?;
        let engines = Arc::new(engines::Engines::new(
            store.clone(),
            vectors,
            data_dir.join("models"),
        ));
        // Models are big: free them after a quiet spell and reload on the next question (NFR-PERF-05).
        {
            let e = engines.clone();
            let after = std::time::Duration::from_secs(
                std::env::var("WISEMANN_IDLE_UNLOAD_SECS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(600),
            );
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(30).min(after)).await;
                    e.unload_idle(after).await;
                }
            });
        }
        let hook: Arc<dyn Fn() + Send + Sync> = {
            let e = engines.clone();
            Arc::new(move || e.kick())
        };
        let indexer = Arc::new(Indexer::with_hook(store.clone(), Some(hook)));
        let watches = {
            let (indexer, store) = (indexer.clone(), store.clone());
            watch::Watches::start(opts.watch_debounce, move |source_id| {
                let (indexer, store) = (indexer.clone(), store.clone());
                tokio::spawn(async move {
                    if let Ok(src) = store.source(&source_id).await {
                        indexer.spawn(src, false);
                    }
                });
            })
        };
        // Resume after a restart: watch every source and pick up files still queued from last time.
        for src in store.list_sources(None).await? {
            if src.watching {
                watches.watch(&src.id, Path::new(&src.path), src.recursive);
            }
            indexer.spawn(src, false);
        }
        let models = Arc::new(models::Models::new(
            data_dir.join("models"),
            opts.catalog,
            opts.model_base_url,
        ));
        Ok(Arc::new(Daemon {
            settings: SettingsFile::new(&data_dir),
            data_dir,
            store,
            confirmations: Confirmations::new(opts.confirm_timeout),
            dev_auto_approve: opts.dev_auto_approve,
            indexer,
            watches,
            models,
            engines,
            update_url: opts.update_url,
            update_lock: tokio::sync::Mutex::new(()),
        }))
    }

    /// True when no background indexing is running (tests and the UI's progress bar use this).
    pub fn is_idle(&self) -> bool {
        self.indexer.is_idle() && self.models.is_idle() && self.engines.is_idle()
    }

    fn memory_bytes(&self) -> u64 {
        run("sysctl", &["-n", "hw.memsize"])
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The viewer's whole-file view of a file that is not a PDF: the file read again with the same parser that
    /// indexed it, plus where the cited passage sits in it. App-only, like `document_bytes`: it is not an action,
    /// and agents get a passage's text from `document_view`, never a whole file. If the file changed since it was
    /// indexed the offsets would point at the wrong words, so it returns no blocks and `changed`.
    pub async fn document_text(&self, passage: &str) -> AppResult<wm_types::DocumentText> {
        let refs = self.store.passage_refs(&[passage.to_owned()]).await?;
        let Some(p) = refs.into_iter().next() else {
            return Err(AppError::new(ErrorCode::NotFound, "passage"));
        };
        let (path, sha, id) = (PathBuf::from(&p.path), p.file_sha256.clone(), p.id.clone());
        // A picture has no text to read again without running recognition once more: the viewer gets the
        // recognised passage itself, marked whole (FR-COL-08).
        if wm_ingest::Kind::from_path(&path) == Some(wm_ingest::Kind::Image) {
            let same = tokio::task::spawn_blocking(move || {
                wm_ingest::hash_file(&path).is_ok_and(|h| h == sha)
            })
            .await
            .unwrap_or(false);
            let len = p.text.chars().count();
            return Ok(wm_types::DocumentText {
                passage_id: id,
                changed: !same,
                blocks: if same {
                    vec![wm_types::DocBlock {
                        text: p.text,
                        page: None,
                        section: None,
                        markdown: false,
                        start: 0,
                    }]
                } else {
                    vec![]
                },
                mark_start: 0,
                mark_end: len,
            });
        }
        let blocks = tokio::task::spawn_blocking(move || {
            let same = wm_ingest::hash_file(&path).is_ok_and(|h| h == sha);
            if !same {
                return Ok(None);
            }
            let kind = wm_ingest::Kind::from_path(&path)
                .ok_or_else(|| AppError::new(ErrorCode::InvalidInput, "unsupported"))?;
            let parsed = wm_ingest::parse(&path, kind)
                .map_err(|e| AppError::new(ErrorCode::Internal, e.code))?;
            Ok::<_, AppError>(Some(parsed.blocks))
        })
        .await
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))??;
        let mut out = vec![];
        let mut base = 0usize;
        for b in blocks.iter().flatten() {
            out.push(wm_types::DocBlock {
                start: base,
                page: b.page,
                section: b.section.clone(),
                markdown: b.markdown,
                text: b.text.clone(),
            });
            base += b.text.chars().count() + 2;
        }
        Ok(wm_types::DocumentText {
            passage_id: id,
            changed: blocks.is_none(),
            blocks: out,
            mark_start: p.char_start,
            mark_end: p.char_end,
        })
    }

    /// Bind the socket and serve until the process ends.
    pub async fn serve(self: Arc<Self>, socket: &Path) -> std::io::Result<()> {
        let listener = wm_ipc::bind(socket).await?;
        wm_ipc::serve(listener, self).await;
        Ok(())
    }
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Free space on the volume holding `path`, from `df -k`.
fn disk_free(path: &Path) -> Option<u64> {
    let p = path.ancestors().find(|a| a.exists())?;
    let out = run("df", &["-k", p.to_str()?])?;
    let kb: u64 = out
        .lines()
        .nth(1)?
        .split_whitespace()
        .nth(3)?
        .parse()
        .ok()?;
    Some(kb * 1024)
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The executable behind a process id, as the kernel knows it (a client can't fake this the way it can
/// fake its declared name). Uses `proc_pidpath`, which also works inside the app sandbox.
fn exe_path(pid: Option<i32>) -> String {
    pid.and_then(|p| libproc::proc_pid::pidpath(p).ok())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

#[async_trait::async_trait]
impl Backend for Daemon {
    async fn system_info(&self) -> AppResult<SystemInfo> {
        Ok(SystemInfo {
            chip: run("sysctl", &["-n", "machdep.cpu.brand_string"])
                .unwrap_or_else(|| "unknown".into()),
            memory_bytes: run("sysctl", &["-n", "hw.memsize"])
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            // Estimated from installed memory until the Metal query lands (see docs/development/m3-notes.md).
            metal_budget_bytes: Some(wm_models::budget_estimate_bytes(self.memory_bytes())),
            disk_free_bytes: disk_free(&self.data_dir),
            macos_version: run("sw_vers", &["-productVersion"]).unwrap_or_else(|| "unknown".into()),
        })
    }

    async fn agent_status(&self) -> AppResult<AgentStatus> {
        Ok(AgentStatus {
            agent_access: self.settings.load().agent_access,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            data_dir: self.data_dir.display().to_string(),
        })
    }

    async fn settings_get(&self) -> AppResult<Settings> {
        Ok(self.settings.load())
    }

    async fn update_status(&self) -> AppResult<UpdateStatus> {
        let _one_at_a_time = self.update_lock.lock().await;
        let settings = self.settings.load();
        let current = env!("CARGO_PKG_VERSION").to_owned();
        let file = self.data_dir.join("update-check.json");
        // `[unix seconds, newest version, its page, the version that asked]`. After an upgrade the old answer
        // is stale (it was asked by the older app), so the first look after it asks again; an older file
        // of three entries reads as nothing cached.
        let cached: Option<(i64, String, String, String)> = std::fs::read_to_string(&file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let mut seen = cached.clone();
        let mut error = None::<String>;
        // Off means off: no request, and nothing left over from an earlier check is shown.
        if settings.update_check {
            let now = unix_now();
            let due = cached
                .as_ref()
                .is_none_or(|(at, _, _, by)| now - at >= 86_400 || *by != current);
            if due && settings.network_allowed {
                // A failed check (offline, rate limit) is not an error for the user: keep what we had and
                // try again the next time someone asks.
                match wm_models::update::latest(
                    settings.network_allowed,
                    self.update_url.as_deref(),
                )
                .await
                {
                    Ok(r) => {
                        let entry = (now, r.version, r.url, current.clone());
                        let _ = std::fs::write(
                            &file,
                            serde_json::to_string(&entry).unwrap_or_default(),
                        );
                        seen = Some(entry);
                    }
                    Err(e) => error = Some(e.detail),
                }
            }
        }
        let shown = seen.filter(|_| settings.update_check);
        Ok(UpdateStatus {
            enabled: settings.update_check,
            available: shown
                .as_ref()
                .is_some_and(|(_, v, _, _)| wm_models::update::is_newer(&current, v)),
            checked_at: shown.as_ref().map(|(at, _, _, _)| *at),
            latest: shown.as_ref().map(|(_, v, _, _)| v.clone()),
            url: shown.map(|(_, _, u, _)| u),
            current,
            error,
        })
    }

    async fn settings_set(&self, patch: Value, from_app: bool) -> AppResult<Settings> {
        self.settings.update(&patch, from_app)
    }

    async fn collection_list(&self) -> AppResult<Vec<Collection>> {
        self.store.list_collections().await
    }

    async fn collection_create(&self, name: &str) -> AppResult<Collection> {
        // Embeddings are stubbed until M3; the model id is fixed by the spec's default.
        self.store.create_collection(name, "bge-m3-q8_0").await
    }

    async fn collection_strict(&self, collection: &str, strict: bool) -> AppResult<()> {
        let id = self.store.resolve_collection(collection).await?;
        self.store.set_strict_citations(&id, strict).await
    }

    async fn collection_rename(&self, collection: &str, name: &str) -> AppResult<()> {
        let id = self.store.resolve_collection(collection).await?;
        self.store.rename_collection(&id, name).await
    }

    async fn collection_delete(&self, collection: &str) -> AppResult<()> {
        let id = self.store.resolve_collection(collection).await?;
        for s in self.store.list_sources(Some(&id)).await? {
            self.watches.unwatch(&s.id);
        }
        self.store.delete_collection(&id).await
    }

    async fn data_wipe(&self) -> AppResult<()> {
        for c in self.store.list_collections().await? {
            self.collection_delete(&c.id).await?;
        }
        self.store.delete_all_threads().await?;
        // Drop the vectors now instead of waiting for the next embedding pass to tidy them.
        wm_retrieve::prune(&self.store, self.engines.index(), engines::EMBED_MODEL).await?;
        Ok(())
    }

    async fn collection_reindex(&self, collection: &str) -> AppResult<()> {
        let id = self.store.resolve_collection(collection).await?;
        for s in self.store.list_sources(Some(&id)).await? {
            self.indexer.spawn(s, true);
        }
        Ok(())
    }

    async fn collection_files(
        &self,
        collection: &str,
        status: Option<&str>,
    ) -> AppResult<Vec<FileInfo>> {
        let id = self.store.resolve_collection(collection).await?;
        self.store.list_files(&id, status).await
    }

    async fn source_list(&self, collection: Option<&str>) -> AppResult<Vec<Source>> {
        let id = match collection {
            Some(c) => Some(self.store.resolve_collection(c).await?),
            None => None,
        };
        self.store.list_sources(id.as_deref()).await
    }

    async fn source_add(&self, collection: &str, path: &str, recursive: bool) -> AppResult<Source> {
        let id = self.store.resolve_collection(collection).await?;
        let p = std::fs::canonicalize(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => AppError::new(ErrorCode::NotFound, path),
            std::io::ErrorKind::PermissionDenied => {
                AppError::new(ErrorCode::PermissionDenied, path)
            }
            _ => AppError::new(ErrorCode::InvalidInput, format!("{path}: {e}")),
        })?;
        let kind = if p.is_dir() { "folder" } else { "file" };
        let src = self
            .store
            .add_source(&id, &p.to_string_lossy(), kind, recursive)
            .await?;
        self.watches.watch(&src.id, &p, src.recursive);
        self.indexer.spawn(src.clone(), false);
        Ok(src)
    }

    async fn source_remove(&self, id: &str) -> AppResult<()> {
        self.watches.unwatch(id);
        self.store.remove_source(id).await
    }

    async fn catalog_list(&self) -> AppResult<Vec<CatalogModel>> {
        let ready: Vec<String> = self
            .store
            .list_models()
            .await?
            .into_iter()
            .filter(|m| m.status == "ready" || m.status == "loaded")
            .map(|m| m.id)
            .collect();
        Ok(wm_models::list_entries(
            self.models.entries(),
            self.memory_bytes(),
            &ready,
        ))
    }

    async fn model_list(&self) -> AppResult<Vec<InstalledModel>> {
        self.models.list(&self.store).await
    }

    async fn model_download(&self, model: &str) -> AppResult<()> {
        let fit = self
            .catalog_list()
            .await?
            .into_iter()
            .find(|m| m.id == model)
            .map(|m| m.fit)
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, format!("model {model}")))?;
        self.models.start(
            self.store.clone(),
            model,
            fit,
            self.settings.load().network_allowed,
            disk_free(&self.data_dir),
            {
                let e = self.engines.clone();
                Arc::new(move || e.kick())
            },
        )
    }

    async fn model_pause(&self, model: &str) -> AppResult<()> {
        self.models.entry(model)?;
        self.models.pause(model);
        Ok(())
    }

    async fn model_remove(&self, model: &str) -> AppResult<()> {
        self.models.remove_files(model).await?;
        self.store.remove_model(model).await
    }

    async fn ask_filtered(
        &self,
        collection: &str,
        question: &str,
        thread: Option<&str>,
        model: Option<&str>,
        filter: &AskFilter,
    ) -> AppResult<Answer> {
        self.ask_with(
            collection,
            question,
            thread,
            model,
            filter,
            ask::Hooks::default(),
        )
        .await
    }

    async fn thread_list(
        &self,
        collection: Option<&str>,
        query: Option<&str>,
        limit: u32,
    ) -> AppResult<Vec<ThreadSummary>> {
        let coll = match collection {
            Some(c) => Some(self.store.resolve_collection(c).await?),
            None => None,
        };
        match query {
            Some(q) => {
                let mut all = self.store.search_threads(q, limit).await?;
                if let Some(c) = &coll {
                    all.retain(|t| &t.collection_id == c);
                }
                Ok(all)
            }
            None => self.store.list_threads(coll.as_deref(), limit).await,
        }
    }

    async fn compare(&self, message: &str) -> AppResult<Comparison> {
        let table = self.context_table().await?;
        let ctx = move |id: &str| table.iter().find(|m| m.0 == id).map_or(4096, |m| m.1);
        let model = self.chosen_model(None).await?;
        compare::compare(&self.store, &self.engines, ctx, model.as_deref(), message).await
    }

    async fn thread_get(&self, id: &str) -> AppResult<Thread> {
        ask::thread_get(&self.store, id).await
    }

    async fn document_view(&self, passage: &str) -> AppResult<wm_types::DocumentView> {
        let refs = self.store.passage_refs(&[passage.to_owned()]).await?;
        // A file that was indexed again has new passage ids: the old one is gone, and that is "not found".
        let Some(p) = refs.into_iter().next() else {
            return Err(AppError::new(ErrorCode::NotFound, "passage"));
        };
        let path = std::path::Path::new(&p.path);
        Ok(wm_types::DocumentView {
            passage_id: p.id,
            file_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            kind: path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default(),
            file_exists: path.is_file(),
            pages: self.store.file_pages(&p.file_id).await?,
            page: p.page,
            section: p.section,
            text: p.text,
            recognised: p.recognised,
            path: p.path,
        })
    }

    async fn thread_delete(&self, id: &str) -> AppResult<()> {
        self.store.delete_thread(id).await
    }

    async fn agent_client_list(&self) -> AppResult<Vec<AgentClient>> {
        self.store.list_clients().await
    }

    async fn agent_client_approve(&self, id: &str, allow_read: bool) -> AppResult<()> {
        self.store.approve_client(id, allow_read).await
    }

    async fn agent_client_remove(&self, id: &str) -> AppResult<()> {
        self.store.remove_client(id).await
    }

    async fn agent_activity_list(&self, limit: u32) -> AppResult<Vec<ActivityEntry>> {
        self.store.list_activity(limit).await
    }

    async fn agent_activity_clear(&self) -> AppResult<()> {
        self.store.clear_activity().await
    }

    async fn confirmation_list(&self) -> AppResult<Vec<Confirmation>> {
        Ok(self.confirmations.list())
    }

    async fn confirmation_answer(&self, id: &str, allow: bool) -> AppResult<()> {
        self.confirmations.answer(id, allow)
    }

    fn settings_now(&self) -> Settings {
        self.settings.load()
    }

    async fn client_for(&self, name: &str, pid: Option<i32>) -> AppResult<AgentClient> {
        let c = self
            .store
            .touch_client(&ClientKey {
                name: name.to_owned(),
                path: exe_path(pid),
            })
            .await?;
        if self.dev_auto_approve && !c.approved {
            self.store.approve_client(&c.id, true).await?;
            return self
                .store
                .touch_client(&ClientKey {
                    name: c.name,
                    path: c.path,
                })
                .await;
        }
        Ok(c)
    }

    async fn confirm(&self, client: &AgentClient, action: &ActionDef, params: &Value) -> bool {
        if self.dev_auto_approve {
            return true;
        }
        self.confirmations
            .request(
                &client.name,
                action.name,
                params,
                action.tier == wm_types::Tier::ReadContent,
            )
            .await
    }

    async fn log_activity(&self, client: &str, action: &str, result: &str) {
        let _ = self.store.log_activity(client, action, result).await;
    }
}

/// Socket clients are agents or scripts: every call goes through the permission gate.
#[async_trait::async_trait]
impl wm_ipc::Handler for Daemon {
    async fn handle(&self, peer: &Peer, method: &str, params: Value) -> AppResult<Value> {
        let origin = Origin::Socket {
            client: peer.name.clone().unwrap_or_else(|| "unknown".into()),
            pid: peer.pid,
        };
        wm_core::call(self, &origin, method, params).await
    }
}
