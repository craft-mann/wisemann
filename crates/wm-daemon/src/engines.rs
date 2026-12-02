//! Loaded models and the embedding backfill. Models load lazily on first use and stay loaded
//! until they have been idle for a while (`unload_idle`, NFR-PERF-05). All inference runs on blocking threads, never on the async runtime.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::sync::Mutex;
use wm_engine_llama::{Embedder, Generator, Reranker};
use wm_retrieve::VectorIndex;
use wm_store::Store;
use wm_types::{AppError, AppResult, ErrorCode, ModelRole};

pub const EMBED_MODEL: &str = "bge-m3-q8_0";
/// The answer model used when none is chosen (owner decision: 8B default, bigger ones are options).
pub const DEFAULT_ANSWER: &str = "qwen3-8b-q4_k_m";
pub const RERANK_MODEL: &str = "bge-reranker-v2-m3-q8_0";

pub struct Engines {
    store: Store,
    index: VectorIndex,
    models_dir: PathBuf,
    embedder: Mutex<Option<Arc<Embedder>>>,
    reranker: Mutex<Option<Arc<Reranker>>>,
    generator: Mutex<Option<(String, Arc<Generator>)>>,
    /// One backfill at a time.
    backfill: Mutex<()>,
    running: AtomicUsize,
    /// Set when the app is quitting: no new model loads, and the backfill stops at its next batch.
    stopping: AtomicBool,
    /// Seconds since the epoch when a model was last asked for.
    last_used: AtomicU64,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Engines {
    pub fn new(store: Store, index: VectorIndex, models_dir: PathBuf) -> Engines {
        Engines {
            store,
            index,
            models_dir,
            embedder: Mutex::new(None),
            reranker: Mutex::new(None),
            generator: Mutex::new(None),
            backfill: Mutex::new(()),
            running: AtomicUsize::new(0),
            stopping: AtomicBool::new(false),
            last_used: AtomicU64::new(now_secs()),
        }
    }

    fn touch(&self) {
        self.last_used.store(now_secs(), Ordering::SeqCst);
    }

    /// Free the models when nothing has used them for `after` and no background work is running.
    /// A model somebody still holds (an answer being written) is kept. Returns how many were unloaded.
    pub async fn unload_idle(&self, after: std::time::Duration) -> usize {
        if self.running.load(Ordering::SeqCst) > 0
            || now_secs().saturating_sub(self.last_used.load(Ordering::SeqCst)) < after.as_secs()
        {
            return 0;
        }
        let mut n = 0;
        let mut e = self.embedder.lock().await;
        if e.as_ref().is_some_and(|x| Arc::strong_count(x) == 1) {
            *e = None;
            n += 1;
        }
        drop(e);
        let mut r = self.reranker.lock().await;
        if r.as_ref().is_some_and(|x| Arc::strong_count(x) == 1) {
            *r = None;
            n += 1;
        }
        drop(r);
        let mut g = self.generator.lock().await;
        if g.as_ref().is_some_and(|(_, x)| Arc::strong_count(x) == 1) {
            *g = None;
            n += 1;
        }
        n
    }

    /// Whether an answer model is in memory (it is the big one; the others load quickly).
    pub async fn generator_loaded(&self) -> bool {
        self.generator.lock().await.is_some()
    }

    /// Models currently in memory (for tests and `status`).
    pub async fn loaded_count(&self) -> usize {
        usize::from(self.embedder.lock().await.is_some())
            + usize::from(self.reranker.lock().await.is_some())
            + usize::from(self.generator.lock().await.is_some())
    }

    /// Drop every loaded model. Call before the process exits: the Metal backend aborts at exit if a model is
    /// still alive (it frees the GPU device while its resources are in use), which showed up as "WiseMann quit
    /// unexpectedly" when quitting. So this first stops background work (the embedding backfill keeps a model
    /// in hand), waits for it, drops the models, and waits for anyone still holding one (an answer being
    /// written) to let go. Each wait is bounded, so quitting is never held up for long.
    pub async fn unload_all(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while self.running.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        let embedder = self.embedder.lock().await.take();
        let reranker = self.reranker.lock().await.take();
        let generator = self.generator.lock().await.take().map(|(_, g)| g);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let held =
            |e: &Option<Arc<Embedder>>, r: &Option<Arc<Reranker>>, g: &Option<Arc<Generator>>| {
                e.as_ref().is_some_and(|x| Arc::strong_count(x) > 1)
                    || r.as_ref().is_some_and(|x| Arc::strong_count(x) > 1)
                    || g.as_ref().is_some_and(|x| Arc::strong_count(x) > 1)
            };
        while held(&embedder, &reranker, &generator) && std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        drop((embedder, reranker, generator));
    }

    /// The vector index (LanceDB), shared with search.
    pub fn index(&self) -> &VectorIndex {
        &self.index
    }

    pub fn is_idle(&self) -> bool {
        self.running.load(Ordering::SeqCst) == 0
    }

    async fn path_of(&self, id: &str) -> Option<PathBuf> {
        self.store
            .list_models()
            .await
            .ok()?
            .into_iter()
            .find(|m| m.id == id && (m.status == "ready" || m.status == "loaded"))
            .and_then(|m| m.path.map(PathBuf::from))
            .filter(|p| p.starts_with(&self.models_dir) || p.exists())
    }

    /// The search model, if it is downloaded. Loads it the first time.
    pub async fn embedder(&self) -> Option<Arc<Embedder>> {
        if self.stopping.load(Ordering::SeqCst) {
            return None;
        }
        self.touch();
        let mut slot = self.embedder.lock().await;
        if let Some(e) = slot.as_ref() {
            return Some(e.clone());
        }
        let path = self.path_of(EMBED_MODEL).await?;
        let e = tokio::task::spawn_blocking(move || Embedder::load(&path))
            .await
            .ok()?
            .ok()?;
        let e = Arc::new(e);
        *slot = Some(e.clone());
        Some(e)
    }

    /// The reranker, if it is downloaded. Loads it the first time.
    pub async fn reranker(&self) -> Option<Arc<Reranker>> {
        if self.stopping.load(Ordering::SeqCst) {
            return None;
        }
        self.touch();
        let mut slot = self.reranker.lock().await;
        if let Some(r) = slot.as_ref() {
            return Some(r.clone());
        }
        let path = self.path_of(RERANK_MODEL).await?;
        let r = tokio::task::spawn_blocking(move || Reranker::load(&path))
            .await
            .ok()?
            .ok()?;
        let r = Arc::new(r);
        *slot = Some(r.clone());
        Some(r)
    }

    /// An answer model: the one asked for, else the default (8B) when installed.
    pub async fn generator(
        &self,
        wanted: Option<&str>,
        ctx: impl Fn(&str) -> u32,
    ) -> AppResult<(String, Arc<Generator>)> {
        if self.stopping.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Internal, "WiseMann is quitting"));
        }
        self.touch();
        let mut slot = self.generator.lock().await;
        let models = self.store.list_models().await?;
        let ready = models.iter().filter(|m| {
            m.role == ModelRole::Answer && (m.status == "ready" || m.status == "loaded")
        });
        let pick = match wanted {
            Some(id) => ready.clone().find(|m| m.id == id).ok_or_else(|| {
                AppError::new(ErrorCode::ModelMissing, format!("{id} is not downloaded"))
            })?,
            // No choice made: the default model (8B) if it is installed, else the largest of the smaller
            // ones, else whatever is there. Bigger models are used only when asked for.
            None => ready
                .max_by_key(|m| {
                    let rank = [DEFAULT_ANSWER, "qwen3-4b-q4_k_m"]
                        .iter()
                        .position(|id| *id == m.id)
                        .map_or(0, |p| 10 - p);
                    (rank, std::cmp::Reverse(m.size_bytes))
                })
                .ok_or_else(|| {
                    AppError::new(ErrorCode::ModelMissing, "no answer model is downloaded")
                })?,
        };
        if let Some((id, g)) = slot.as_ref() {
            if *id == pick.id {
                return Ok((id.clone(), g.clone()));
            }
        }
        let path = PathBuf::from(
            pick.path
                .clone()
                .ok_or_else(|| AppError::new(ErrorCode::ModelMissing, "no file"))?,
        );
        let (id, n_ctx) = (pick.id.clone(), ctx(&pick.id).clamp(2048, 8192));
        *slot = None; // free the old one before loading the next
        let g = tokio::task::spawn_blocking(move || Generator::load(&path, n_ctx))
            .await
            .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))??;
        let g = Arc::new(g);
        *slot = Some((id.clone(), g.clone()));
        Ok((id, g))
    }

    /// Embed every passage that has no vector yet, in batches. Safe to call often.
    pub fn kick(self: &Arc<Self>) {
        self.running.fetch_add(1, Ordering::SeqCst);
        let me = self.clone();
        tokio::spawn(async move {
            let _ = me.backfill_all().await;
            me.running.fetch_sub(1, Ordering::SeqCst);
        });
    }

    async fn backfill_all(&self) -> AppResult<()> {
        let _one = self.backfill.lock().await;
        let Some(embedder) = self.embedder().await else {
            return Ok(()); // no search model yet: keyword search still works
        };
        loop {
            if self.stopping.load(Ordering::SeqCst) {
                return Ok(()); // quitting: stop between batches
            }
            let batch = self.store.passages_to_embed(EMBED_MODEL, 32).await?;
            if batch.is_empty() {
                // Nothing left to embed: also drop vectors of passages that no longer exist.
                wm_retrieve::prune(&self.store, &self.index, EMBED_MODEL).await?;
                return Ok(());
            }
            let texts: Vec<String> = batch.iter().map(|p| p.text.clone()).collect();
            let e = embedder.clone();
            let vecs = tokio::task::spawn_blocking(move || e.embed(&texts))
                .await
                .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))??;
            wm_retrieve::store_vectors(
                &self.store,
                &self.index,
                EMBED_MODEL,
                batch.into_iter().zip(vecs).collect(),
            )
            .await?;
        }
    }
}

/// Scores how well a passage supports a sentence: the larger of word overlap (exact for same-language
/// answers) and embedding similarity (works across languages). Runs on a blocking thread.
pub struct SupportScorer {
    pub embedder: Option<Arc<Embedder>>,
    /// When present it decides alone: reading sentence and passage together is the most reliable check.
    pub reranker: Option<Arc<Reranker>>,
    cache: std::cell::RefCell<HashMap<String, Vec<f32>>>,
}

impl SupportScorer {
    pub fn new(embedder: Option<Arc<Embedder>>, reranker: Option<Arc<Reranker>>) -> Self {
        SupportScorer {
            embedder,
            reranker,
            cache: Default::default(),
        }
    }

    fn vec(&self, e: &Embedder, text: &str) -> Option<Vec<f32>> {
        if let Some(v) = self.cache.borrow().get(text) {
            return Some(v.clone());
        }
        let v = e.embed(&[text.to_owned()]).ok()?.pop()?;
        self.cache.borrow_mut().insert(text.to_owned(), v.clone());
        Some(v)
    }
}

/// Cosine similarity at or below this counts as no support; the score rises linearly to 1.0 at
/// `COS_FULL`. bge-m3 gives related sentence/passage pairs roughly 0.5 to 0.8 and unrelated ones below 0.4.
pub const COS_FLOOR: f32 = 0.35;
pub const COS_FULL: f32 = 0.70;

impl wm_answer::Scorer for SupportScorer {
    fn support(&self, sentence: &str, passage: &str) -> f32 {
        if let Some(r) = &self.reranker {
            let plain = wm_answer::without_markers(sentence);
            return r
                .score(&plain, &[passage.to_owned()])
                .ok()
                .and_then(|v| v.first().copied())
                .unwrap_or(0.0);
        }
        let lexical = wm_answer::Lexical.support(sentence, passage);
        let semantic = self
            .embedder
            .as_deref()
            .and_then(|e| {
                let (a, b) = (self.vec(e, sentence)?, self.vec(e, passage)?);
                Some(a.iter().zip(&b).map(|(x, y)| x * y).sum::<f32>())
            })
            .map(|cos| ((cos - COS_FLOOR) / (COS_FULL - COS_FLOOR)).clamp(0.0, 1.0))
            .unwrap_or(0.0);
        lexical.max(semantic)
    }
}
