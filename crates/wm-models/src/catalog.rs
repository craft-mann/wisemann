use serde::Deserialize;
use wm_types::{CatalogModel, Fit, ModelRole};

/// A catalog entry. `sha256`, `revision` and `size_bytes` are pinned by `tools/pin_catalog.py`; an
/// entry with an empty hash is never downloaded.
#[derive(Debug, Clone, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub role: ModelRole,
    pub name: String,
    pub repo: String,
    pub file: String,
    pub revision: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub layers: u64,
    pub kv_heads: u64,
    pub head_dim: u64,
    pub license: String,
}

#[derive(Deserialize)]
struct File {
    model: Vec<CatalogEntry>,
}

const CATALOG: &str = include_str!("../catalog.toml");

pub fn catalog() -> Vec<CatalogEntry> {
    toml::from_str::<File>(CATALOG)
        .expect("catalog.toml is valid (checked by a test)")
        .model
}

pub fn find(id: &str) -> Option<CatalogEntry> {
    catalog().into_iter().find(|m| m.id == id)
}

const GB: u64 = 1_000_000_000;
/// Fixed overhead of the formula (spec 02, "Memory estimate").
const OVERHEAD: u64 = 600_000_000;

/// Contexts tried for an answer model, best first: the spec's default (16,384 tokens, f16 KV cache),
/// then a q8_0 KV cache (half the size), then shorter contexts. The loader uses the first one that fits.
pub const CONTEXT_STEPS: [(u64, u64); 4] = [(16_384, 2), (16_384, 1), (8_192, 1), (4_096, 1)];
/// The search model and reranker see one passage at a time.
const SUPPORT_CONTEXT: u64 = 1_024;

impl CatalogEntry {
    /// Weights plus KV cache: `W + 2 * L * C * H_kv * d * b` (the spec's formula without `O`).
    fn weights_and_kv(&self, ctx: u64, kv_bytes: u64) -> u64 {
        self.size_bytes + 2 * self.layers * ctx * self.kv_heads * self.head_dim * kv_bytes
    }

    /// The whole formula, `M = W + 2 * L * C * H_kv * d * b + O`, at one context and KV precision.
    pub fn estimate_at(&self, ctx: u64, kv_bytes: u64) -> u64 {
        self.weights_and_kv(ctx, kv_bytes) + OVERHEAD
    }

    /// At the spec's defaults (16,384 tokens for an answer model, f16 KV).
    pub fn estimate_bytes(&self) -> u64 {
        match self.role {
            ModelRole::Answer => self.estimate_at(CONTEXT_STEPS[0].0, CONTEXT_STEPS[0].1),
            _ => self.estimate_at(SUPPORT_CONTEXT, 2),
        }
    }
}

/// The GPU memory budget macOS gives one process (`recommendedMaxWorkingSetSize`). Until the real Metal
/// query lands this is estimated from installed memory: about two thirds on smaller Macs and three
/// quarters from 36 GB up, which matches what Apple Silicon reports in practice.
pub fn budget_estimate_bytes(memory_bytes: u64) -> u64 {
    if memory_bytes >= 36 * GB {
        memory_bytes / 4 * 3
    } else {
        memory_bytes / 3 * 2
    }
}

/// `Fits` up to 80% of the budget, `Slow` up to the budget, else `WontFit`. `extra` is the memory the
/// search model and reranker take on top of an answer model (always loaded with it).
pub fn fit_for(estimate: u64, extra: u64, budget: u64) -> Fit {
    let total = estimate + extra;
    if total <= budget / 5 * 4 {
        Fit::Fits
    } else if total <= budget {
        Fit::Slow
    } else {
        Fit::WontFit
    }
}

/// The largest answer model that is ever recommended by default.
pub const DEFAULT_ANSWER_CEILING: &str = "qwen3-8b-q4_k_m";

/// The catalog with fit and the recommendation for a machine: the largest answer model that `Fits`
/// (FR-ONB-04). The search model and reranker always load with an answer model, so their weights and
/// KV cache count on top of it; the fixed overhead is counted once because it is one engine process.
/// `installed` ids are marked so the UI shows "Installed".
pub fn list_for(memory_bytes: u64, installed: &[String]) -> Vec<CatalogModel> {
    list_entries(&catalog(), memory_bytes, installed)
}

/// [`list_for`] over a given set of entries (the daemon passes a smaller catalog in tests).
pub fn list_entries(
    all: &[CatalogEntry],
    memory_bytes: u64,
    installed: &[String],
) -> Vec<CatalogModel> {
    let budget = budget_estimate_bytes(memory_bytes);
    let support: u64 = all
        .iter()
        .filter(|m| m.role != ModelRole::Answer)
        .map(|m| m.weights_and_kv(SUPPORT_CONTEXT, 2))
        .sum();
    let mut out: Vec<CatalogModel> = all
        .iter()
        .map(|m| {
            let (estimate, fit, context) = match m.role {
                ModelRole::Answer => {
                    // The longest context that fits; if none does, the shortest, reported as it is.
                    let step = CONTEXT_STEPS
                        .iter()
                        .find(|(c, b)| fit_for(m.estimate_at(*c, *b), support, budget) == Fit::Fits)
                        .or(CONTEXT_STEPS.last())
                        .expect("steps are not empty");
                    let e = m.estimate_at(step.0, step.1);
                    (e + support, fit_for(e, support, budget), step.0 as u32)
                }
                _ => {
                    let e = m.estimate_bytes();
                    (e, fit_for(e, 0, budget), SUPPORT_CONTEXT as u32)
                }
            };
            CatalogModel {
                id: m.id.clone(),
                role: m.role,
                name: m.name.clone(),
                size_bytes: m.size_bytes,
                estimate_bytes: estimate,
                fit,
                context_tokens: context,
                recommended: false,
                installed: installed.contains(&m.id),
            }
        })
        .collect();
    // The recommendation is the largest answer model that fits comfortably. When none does (an 8 GB Mac),
    // the smallest is recommended anyway, marked "runs slowly", because the user needs something to start.
    let mut answers: Vec<usize> = (0..out.len())
        .filter(|&i| out[i].role == ModelRole::Answer)
        .collect();
    answers.sort_by_key(|&i| out[i].size_bytes);
    // Bigger models stay available as options but are never the default: 8B is the sweet spot of
    // quality and speed on the machines this app targets (owner decision, see docs/development/m4-notes.md).
    let ceiling = out
        .iter()
        .find(|m| m.id == DEFAULT_ANSWER_CEILING)
        .map_or(u64::MAX, |m| m.size_bytes);
    let pick = answers
        .iter()
        .rev()
        .filter(|&&i| out[i].size_bytes <= ceiling)
        .find(|&&i| out[i].fit == Fit::Fits)
        .or(answers.first())
        .copied();
    for (i, m) in out.iter_mut().enumerate() {
        m.recommended = match m.role {
            ModelRole::Answer => Some(i) == pick,
            _ => true, // the search model and reranker are always recommended
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_is_pinned_and_complete() {
        let c = catalog();
        assert_eq!(c.len(), 6);
        for m in &c {
            assert_eq!(m.sha256.len(), 64, "{} is pinned", m.id);
            assert_eq!(m.revision.len(), 40, "{} has a commit revision", m.id);
            assert!(m.size_bytes > 100_000_000);
            assert!(!m.license.is_empty());
        }
        assert!(find("bge-m3-q8_0").is_some() && find("nope").is_none());
    }

    #[test]
    fn estimate_follows_the_formula() {
        let m = find("qwen3-14b-q4_k_m").unwrap();
        // 2 * 40 layers * 16384 ctx * 8 kv heads * 128 dim * 2 bytes = 2,684,354,560
        assert_eq!(
            m.estimate_bytes(),
            m.size_bytes + 2_684_354_560 + 600_000_000
        );
        // A q8_0 KV cache halves the cache part.
        assert_eq!(
            m.estimate_at(16_384, 1),
            m.size_bytes + 1_342_177_280 + 600_000_000
        );
    }

    fn pick(gb: u64) -> (String, Fit, u32) {
        let m = list_for(gb * GB, &[])
            .into_iter()
            .find(|m| m.role == ModelRole::Answer && m.recommended)
            .unwrap();
        (m.id, m.fit, m.context_tokens)
    }

    #[test]
    fn recommendation_scales_with_memory() {
        // The floor machine (MacBook Air M1, 8 GB) still gets a model, marked "runs slowly", on a short context.
        assert_eq!(pick(8), ("qwen3-4b-q4_k_m".into(), Fit::Slow, 4_096));
        assert_eq!(pick(16).0, "qwen3-8b-q4_k_m");
        // Bigger machines still get 8B by default; 14B and 32B are options (they fit, they are not pushed).
        assert_eq!(pick(24).0, "qwen3-8b-q4_k_m");
        assert_eq!(pick(64).0, "qwen3-8b-q4_k_m");
        let l = list_for(64 * GB, &[]);
        assert_eq!(
            l.iter().find(|m| m.id == "qwen3-32b-q4_k_m").unwrap().fit,
            Fit::Fits
        );
    }

    /// Spec finding (see docs/development/m3-notes.md): the spec names Qwen3 14B for the 18 GB reference
    /// machine, but its own memory rule puts 14B over 80% of that machine's budget, so it is "runs slowly".
    #[test]
    fn the_reference_machine_gets_8b_comfortably_and_14b_slowly() {
        let l = list_for(18 * GB, &[]);
        let fit = |id: &str| l.iter().find(|m| m.id == id).unwrap().fit;
        assert_eq!(fit("qwen3-8b-q4_k_m"), Fit::Fits);
        assert_eq!(fit("qwen3-14b-q4_k_m"), Fit::Slow);
        assert_eq!(pick(18).0, "qwen3-8b-q4_k_m");
    }

    #[test]
    fn models_over_the_budget_cannot_be_chosen_and_slow_ones_are_marked() {
        let l = list_for(8 * GB, &[]);
        let get = |id: &str| l.iter().find(|m| m.id == id).unwrap().fit;
        assert_eq!(get("qwen3-32b-q4_k_m"), Fit::WontFit);
        assert_eq!(get("qwen3-14b-q4_k_m"), Fit::WontFit);
        assert_eq!(get("qwen3-8b-q4_k_m"), Fit::WontFit);
        assert_eq!(get("bge-m3-q8_0"), Fit::Fits);
        let l = list_for(18 * GB, &["bge-m3-q8_0".into()]);
        assert!(l.iter().find(|m| m.id == "bge-m3-q8_0").unwrap().installed);
        assert!(
            !l.iter()
                .find(|m| m.id == "qwen3-4b-q4_k_m")
                .unwrap()
                .installed
        );
    }

    #[test]
    fn budget_estimate_matches_what_apple_silicon_reports() {
        assert_eq!(budget_estimate_bytes(16 * GB) / GB, 10);
        assert_eq!(budget_estimate_bytes(64 * GB) / GB, 48);
    }
}
