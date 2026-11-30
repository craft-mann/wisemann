//! The reranker on Metal. Skipped when bge-reranker-v2-m3-q8_0.gguf is not in ~/.wisemann-dev/models.
use wm_engine_llama::Reranker;

#[test]
fn relevant_passages_score_far_above_irrelevant_ones_in_both_languages() {
    let Some(p) = std::env::var_os("HOME")
        .map(|h| {
            std::path::PathBuf::from(h).join(".wisemann-dev/models/bge-reranker-v2-m3-q8_0.gguf")
        })
        .filter(|p| p.exists())
    else {
        eprintln!("SKIPPED: reranker model not found");
        return;
    };
    let r = Reranker::load(&p).unwrap();
    let docs = vec![
        "Employees receive twenty five days of annual leave.".to_string(),
        "Hosting costs twelve hundred dollars per month.".to_string(),
    ];
    let s = r
        .score("How many days of annual leave do I get?", &docs)
        .unwrap();
    println!("en: {s:?}");
    assert!(s[0] > 0.5 && s[1] < 0.2, "{s:?}");
    let v = r
        .score("Bao nhiêu ngày nghỉ phép hàng năm?", &docs)
        .unwrap();
    println!("vi: {v:?}");
    assert!(v[0] > v[1] + 0.3, "{v:?}");
}
