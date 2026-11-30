//! Spike S3 and FR-MOD: the real search model on Metal. Skipped (loudly) when the model file is absent.
//! Get it with `wisemann model download bge-m3-q8_0`, then point WISEMANN_TEST_EMBED_MODEL at it
//! (default: ~/.wisemann-dev/models/bge-m3-q8_0.gguf).

use std::path::PathBuf;
use std::time::Instant;

use wm_engine_llama::Embedder;

fn model() -> Option<PathBuf> {
    let p = std::env::var_os("WISEMANN_TEST_EMBED_MODEL")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".wisemann-dev/models/bge-m3-q8_0.gguf"))
        })?;
    p.exists().then_some(p)
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[test]
fn embeds_on_metal_and_ranks_by_meaning_across_languages() {
    let Some(path) = model() else {
        eprintln!("SKIPPED: bge-m3-q8_0.gguf not found; see the header of this test");
        return;
    };
    let t = Instant::now();
    let e = Embedder::load(&path).expect("loads");
    println!("load: {:?}", t.elapsed());
    assert_eq!(e.dimensions(), 1024);

    let texts: Vec<String> = [
        "Employees receive twenty five days of annual leave.", // 0: the answer
        "The office is closed on public holidays.",            // 1: related, different
        "Hosting costs twelve hundred dollars per month.",     // 2: unrelated
        "Bao nhiêu ngày nghỉ phép hàng năm?",                  // 3: Vietnamese question about leave
        "How many days of annual leave do I get?",             // 4: English question
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let t = Instant::now();
    let v = e.embed(&texts).expect("embeds");
    println!("embed 5 texts: {:?}", t.elapsed());
    assert_eq!(v.len(), 5);
    for x in &v {
        assert_eq!(x.len(), 1024);
        assert!((dot(x, x) - 1.0).abs() < 1e-3, "unit length");
    }
    assert!(
        dot(&v[4], &v[0]) > dot(&v[4], &v[2]),
        "English question finds the leave passage"
    );
    assert!(dot(&v[4], &v[0]) > dot(&v[4], &v[1]));
    assert!(
        dot(&v[3], &v[0]) > dot(&v[3], &v[2]),
        "a Vietnamese question finds the English passage (cross-language search)"
    );
    assert!(
        dot(&v[3], &v[4]) > 0.6,
        "same question in two languages is close: {}",
        dot(&v[3], &v[4])
    );
}

#[test]
fn a_missing_model_is_a_clean_error() {
    let e = Embedder::load(std::path::Path::new("/no/such/model.gguf"))
        .err()
        .unwrap();
    assert_eq!(e.code, wm_types::ErrorCode::ModelMissing);
}
