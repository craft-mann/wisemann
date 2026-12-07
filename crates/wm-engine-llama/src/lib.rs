//! The built-in engine: llama.cpp on Metal through `llama-cpp-2` (M3). The Rust side stays safe; the
//! unsafe FFI lives inside that crate.
//!
//! Embeddings (the search model), reranking (a cross-encoder) and generation (the answer model).

use std::num::NonZeroU32;
use std::path::Path;
use std::sync::OnceLock;

use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::DecodeError;
use wm_types::{AppError, ErrorCode};

/// llama.cpp's backend can be initialised once per process.
fn backend() -> Result<&'static LlamaBackend, AppError> {
    static BACKEND: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
    BACKEND
        .get_or_init(|| {
            let mut b = LlamaBackend::init().map_err(|e| e.to_string())?;
            b.void_logs(); // llama.cpp's own logging is noisy; our logs carry codes only
            Ok(b)
        })
        .as_ref()
        .map_err(|e| AppError::new(ErrorCode::Internal, e.clone()))
}

fn model_err(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::ModelMissing, e.to_string())
}
fn engine_err(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Internal, e.to_string())
}

/// A failed decode. llama.cpp reports a command buffer the GPU could not finish (in practice "Insufficient
/// Memory" from Metal when the model, other apps and other WiseMann work together fill the GPU) as a code
/// below -1, and a full context as 1. Both mean "not enough memory right now", which the app can explain
/// and retry, unlike an internal error.
fn decode_err(e: DecodeError) -> AppError {
    match e {
        DecodeError::Unknown(code) if code < -1 => AppError::new(
            ErrorCode::ModelOom,
            format!(
                "the GPU could not finish the work (llama.cpp code {code}), usually out of memory"
            ),
        ),
        DecodeError::NoKvCacheSlot => {
            AppError::new(ErrorCode::ModelOom, "no room left in the model's context")
        }
        other => engine_err(other),
    }
}

/// A context could not be created: the GPU buffers for it did not fit.
fn context_err(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::ModelOom, e.to_string())
}

/// Run `work` again once, after a short pause, when it fails for lack of memory. GPU memory is often short
/// only for a moment (another process finishing, a model being unloaded), and a second try on a fresh context
/// then works; a model that really does not fit fails the same way twice and the error is shown.
fn retry_once_on_oom<T>(mut work: impl FnMut() -> Result<T, AppError>) -> Result<T, AppError> {
    match work() {
        Err(e) if e.code == ErrorCode::ModelOom => {
            std::thread::sleep(std::time::Duration::from_millis(400));
            work()
        }
        other => other,
    }
}

/// All layers on the GPU (`n_gpu_layers = 999`, spec 02 "Loading").
const GPU_LAYERS: u32 = 999;

/// A loaded search model.
pub struct Embedder {
    model: LlamaModel,
    /// Longest text, in tokens; longer text is cut (passages are about 300 tokens).
    max_tokens: usize,
}

impl Embedder {
    pub fn load(path: &Path) -> Result<Embedder, AppError> {
        if !path.exists() {
            return Err(AppError::new(
                ErrorCode::ModelMissing,
                "model file not found",
            ));
        }
        let b = backend()?;
        let model = LlamaModel::load_from_file(
            b,
            path,
            &LlamaModelParams::default().with_n_gpu_layers(GPU_LAYERS),
        )
        .map_err(model_err)?;
        Ok(Embedder {
            model,
            max_tokens: 2048,
        })
    }

    /// Vector length (1024 for BGE-M3).
    pub fn dimensions(&self) -> usize {
        self.model.n_embd() as usize
    }

    /// One L2-normalised vector per text, in order. Normalised so a dot product is cosine similarity.
    pub fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AppError> {
        retry_once_on_oom(|| self.embed_once(texts))
    }

    fn embed_once(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AppError> {
        let b = backend()?;
        let ctx_params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.max_tokens as u32))
            .with_n_batch(self.max_tokens as u32)
            .with_n_ubatch(self.max_tokens as u32)
            .with_embeddings(true)
            .with_pooling_type(LlamaPoolingType::Cls);
        let mut ctx = self.model.new_context(b, ctx_params).map_err(context_err)?;
        let vocab = self.model.vocab();
        let mut out = Vec::with_capacity(texts.len());
        for t in texts {
            let mut tokens = vocab.tokenize(t.as_bytes(), true, false);
            tokens.truncate(self.max_tokens);
            let mut batch = LlamaBatch::new(self.max_tokens, 1);
            batch.add_sequence(&tokens, 0, false).map_err(engine_err)?;
            ctx.clear_kv_cache();
            ctx.decode(&mut batch).map_err(decode_err)?;
            let v = ctx.embeddings_seq_ith(0).map_err(engine_err)?;
            out.push(normalise(v));
        }
        Ok(out)
    }
}

/// A loaded reranker: scores how well a passage answers a question, reading both together (more accurate
/// than comparing two separate vectors, so it orders the top candidates and checks citations).
pub struct Reranker {
    model: LlamaModel,
    max_tokens: usize,
}

impl Reranker {
    pub fn load(path: &Path) -> Result<Reranker, AppError> {
        if !path.exists() {
            return Err(AppError::new(
                ErrorCode::ModelMissing,
                "model file not found",
            ));
        }
        let b = backend()?;
        let model = LlamaModel::load_from_file(
            b,
            path,
            &LlamaModelParams::default().with_n_gpu_layers(GPU_LAYERS),
        )
        .map_err(model_err)?;
        Ok(Reranker {
            model,
            max_tokens: 2048,
        })
    }

    /// One relevance score in 0..1 per document, in order (a sigmoid over the model's raw score).
    pub fn score(&self, query: &str, docs: &[String]) -> Result<Vec<f32>, AppError> {
        retry_once_on_oom(|| self.score_once(query, docs))
    }

    fn score_once(&self, query: &str, docs: &[String]) -> Result<Vec<f32>, AppError> {
        let b = backend()?;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.max_tokens as u32))
            .with_n_batch(self.max_tokens as u32)
            .with_n_ubatch(self.max_tokens as u32)
            .with_embeddings(true)
            .with_pooling_type(LlamaPoolingType::Rank);
        let mut ctx = self.model.new_context(b, params).map_err(context_err)?;
        let vocab = self.model.vocab();
        let q = vocab.tokenize(query.as_bytes(), false, false);
        let mut out = Vec::with_capacity(docs.len());
        for d in docs {
            // [BOS] query [EOS] [SEP] document [EOS], the layout llama.cpp uses for this model family.
            let mut t = vec![vocab.bos()];
            t.extend(q.iter().take(self.max_tokens / 4));
            t.push(vocab.eos());
            t.push(vocab.sep());
            let room = self.max_tokens.saturating_sub(t.len() + 1);
            t.extend(
                vocab
                    .tokenize(d.as_bytes(), false, false)
                    .into_iter()
                    .take(room),
            );
            t.push(vocab.eos());
            let mut batch = LlamaBatch::new(self.max_tokens, 1);
            batch.add_sequence(&t, 0, false).map_err(engine_err)?;
            ctx.clear_kv_cache();
            ctx.decode(&mut batch).map_err(decode_err)?;
            let raw = ctx.embeddings_seq_ith(0).map_err(engine_err)?;
            let logit = raw.first().copied().unwrap_or(f32::MIN);
            out.push(1.0 / (1.0 + (-logit).exp()));
        }
        Ok(out)
    }
}

/// A loaded answer model.
pub struct Generator {
    model: LlamaModel,
    n_ctx: u32,
}

/// What a generation produced.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub text: String,
    pub prompt_tokens: usize,
    pub new_tokens: usize,
    pub tokens_per_second: f32,
    /// False when the caller stopped it, or it hit `max_new_tokens`.
    pub finished: bool,
}

impl Generator {
    /// `n_ctx` is the context length (prompt plus answer), chosen by the caller from the memory estimate.
    pub fn load(path: &Path, n_ctx: u32) -> Result<Generator, AppError> {
        if !path.exists() {
            return Err(AppError::new(
                ErrorCode::ModelMissing,
                "model file not found",
            ));
        }
        let b = backend()?;
        let model = LlamaModel::load_from_file(
            b,
            path,
            &LlamaModelParams::default().with_n_gpu_layers(GPU_LAYERS),
        )
        .map_err(model_err)?;
        Ok(Generator { model, n_ctx })
    }

    /// Run the model's chat template over `messages` (role, content) and generate greedily, calling
    /// `on_piece` with each new piece of text. Return false from it to stop early.
    pub fn generate(
        &self,
        messages: &[(&str, &str)],
        max_new_tokens: usize,
        mut on_piece: impl FnMut(&str) -> bool,
    ) -> Result<Generated, AppError> {
        // A second try is only safe while nothing has reached the caller (the reader would see the start twice).
        let mut emitted = false;
        let first = self.generate_once(messages, max_new_tokens, |p| {
            emitted = true;
            on_piece(p)
        });
        match first {
            Err(e) if e.code == ErrorCode::ModelOom && !emitted => {
                std::thread::sleep(std::time::Duration::from_millis(400));
                self.generate_once(messages, max_new_tokens, on_piece)
            }
            other => other,
        }
    }

    fn generate_once(
        &self,
        messages: &[(&str, &str)],
        max_new_tokens: usize,
        mut on_piece: impl FnMut(&str) -> bool,
    ) -> Result<Generated, AppError> {
        let b = backend()?;
        let chat: Vec<LlamaChatMessage> = messages
            .iter()
            .map(|(r, c)| LlamaChatMessage::new((*r).to_owned(), (*c).to_owned()))
            .collect::<Result<_, _>>()
            .map_err(engine_err)?;
        let tmpl = self.model.chat_template(None).map_err(engine_err)?;
        let prompt = self
            .model
            .apply_chat_template(&tmpl, &chat, true)
            .map_err(engine_err)?;
        let vocab = self.model.vocab();
        let tokens = vocab.tokenize(prompt.as_bytes(), false, true);
        if tokens.len() + max_new_tokens > self.n_ctx as usize {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                format!("prompt of {} tokens does not fit the context", tokens.len()),
            ));
        }
        let mut ctx = self
            .model
            .new_context(
                b,
                LlamaContextParams::default()
                    .with_n_ctx(NonZeroU32::new(self.n_ctx))
                    .with_n_batch(self.n_ctx.min(2048)),
            )
            .map_err(context_err)?;
        let mut batch = LlamaBatch::new(self.n_ctx.min(2048) as usize, 1);
        // Feed the prompt in batches; only the last token needs logits.
        let mut pos = 0usize;
        while pos < tokens.len() {
            batch.clear();
            let end = (pos + 2048).min(tokens.len());
            for (i, t) in tokens[pos..end].iter().enumerate() {
                batch
                    .add(
                        *t,
                        (pos + i) as i32,
                        &[0],
                        end == tokens.len() && pos + i == end - 1,
                    )
                    .map_err(engine_err)?;
            }
            ctx.decode(&mut batch).map_err(decode_err)?;
            pos = end;
        }
        let mut sampler = LlamaSampler::greedy();
        let started = std::time::Instant::now();
        let (mut text, mut pending, mut n, mut finished) =
            (String::new(), Vec::<u8>::new(), 0usize, false);
        let mut cur = tokens.len();
        while n < max_new_tokens {
            let t = sampler.sample(&ctx, batch.n_tokens() - 1);
            if vocab.is_eog(t) {
                finished = true;
                break;
            }
            pending.extend(vocab.token_to_piece(t, false, None));
            // Emit only whole UTF-8 characters; a split character waits for its next bytes.
            let valid = match std::str::from_utf8(&pending) {
                Ok(s) => s.len(),
                Err(e) => e.valid_up_to(),
            };
            if valid > 0 {
                let piece = String::from_utf8_lossy(&pending[..valid]).into_owned();
                pending.drain(..valid);
                text.push_str(&piece);
                if !on_piece(&piece) {
                    break;
                }
            }
            n += 1;
            batch.clear();
            batch.add(t, cur as i32, &[0], true).map_err(engine_err)?;
            cur += 1;
            ctx.decode(&mut batch).map_err(decode_err)?;
        }
        let secs = started.elapsed().as_secs_f32().max(1e-3);
        Ok(Generated {
            text,
            prompt_tokens: tokens.len(),
            new_tokens: n,
            tokens_per_second: n as f32 / secs,
            finished,
        })
    }
}

fn normalise(v: &[f32]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n == 0.0 {
        return v.to_vec();
    }
    v.iter().map(|x| x / n).collect()
}

#[cfg(test)]
mod tests {
    use super::normalise;

    #[test]
    fn a_gpu_that_ran_out_of_memory_is_reported_as_such_and_tried_once_more() {
        use super::{decode_err, retry_once_on_oom};
        use llama_cpp_2::DecodeError;
        use wm_types::{AppError, ErrorCode};
        // llama.cpp's "-3" (command buffer failed, Metal out of memory) and a full context are memory errors.
        assert_eq!(
            decode_err(DecodeError::Unknown(-3)).code,
            ErrorCode::ModelOom
        );
        assert_eq!(
            decode_err(DecodeError::NoKvCacheSlot).code,
            ErrorCode::ModelOom
        );
        // An empty batch is a bug in our code, not memory.
        assert_eq!(
            decode_err(DecodeError::NTokensZero).code,
            ErrorCode::Internal
        );
        // One retry: a transient failure is hidden, a lasting one is reported after exactly two tries.
        let mut tries = 0;
        let ok = retry_once_on_oom(|| {
            tries += 1;
            if tries == 1 {
                Err(AppError::new(ErrorCode::ModelOom, "x"))
            } else {
                Ok(7)
            }
        });
        assert_eq!((ok.unwrap(), tries), (7, 2));
        let mut tries = 0;
        let bad: Result<u8, _> = retry_once_on_oom(|| {
            tries += 1;
            Err(AppError::new(ErrorCode::ModelOom, "x"))
        });
        assert_eq!((bad.is_err(), tries), (true, 2));
        // Other errors are not retried.
        let mut tries = 0;
        let _: Result<u8, _> = retry_once_on_oom(|| {
            tries += 1;
            Err(AppError::new(ErrorCode::Internal, "x"))
        });
        assert_eq!(tries, 1);
    }

    #[test]
    fn vectors_are_unit_length_and_zero_stays_zero() {
        let v = normalise(&[3.0, 4.0]);
        assert!((v[0] - 0.6).abs() < 1e-6 && (v[1] - 0.8).abs() < 1e-6);
        assert_eq!(normalise(&[0.0, 0.0]), vec![0.0, 0.0]);
    }
}
