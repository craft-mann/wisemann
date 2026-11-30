//! The built-in engine: llama.cpp on Metal through `llama-cpp-2` (M3). The Rust side stays safe; the
//! unsafe FFI lives inside that crate.
//!
//! This first slice does embeddings (the search model). Generation and reranking follow.

use std::num::NonZeroU32;
use std::path::Path;
use std::sync::OnceLock;

use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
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
            return Err(AppError::new(ErrorCode::ModelMissing, "model file not found"));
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
        let b = backend()?;
        let ctx_params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.max_tokens as u32))
            .with_n_batch(self.max_tokens as u32)
            .with_n_ubatch(self.max_tokens as u32)
            .with_embeddings(true)
            .with_pooling_type(LlamaPoolingType::Cls);
        let mut ctx = self.model.new_context(b, ctx_params).map_err(engine_err)?;
        let vocab = self.model.vocab();
        let mut out = Vec::with_capacity(texts.len());
        for t in texts {
            let mut tokens = vocab.tokenize(t.as_bytes(), true, false);
            tokens.truncate(self.max_tokens);
            let mut batch = LlamaBatch::new(self.max_tokens, 1);
            batch.add_sequence(&tokens, 0, false).map_err(engine_err)?;
            ctx.clear_kv_cache();
            ctx.decode(&mut batch).map_err(engine_err)?;
            let v = ctx.embeddings_seq_ith(0).map_err(engine_err)?;
            out.push(normalise(v));
        }
        Ok(out)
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
    fn vectors_are_unit_length_and_zero_stays_zero() {
        let v = normalise(&[3.0, 4.0]);
        assert!((v[0] - 0.6).abs() < 1e-6 && (v[1] - 0.8).abs() < 1e-6);
        assert_eq!(normalise(&[0.0, 0.0]), vec![0.0, 0.0]);
    }
}
