//! Evaluation harness (NFR-QUAL-01, NFR-QUAL-02). Runs the real stack (real models on Metal) over a public
//! dataset and reports numbers; it never edits the product to pass.
//!
//! The document-set evaluation (`--set`) asks the questions in `eval/questions/` over the public corpus from
//! `eval/fetch-corpus.py` and writes every failure to the results file; see `set.rs`.
//!
//! ```text
//! eval/fetch.sh
//! cargo run --release -p wm-eval -- --articles 5 --per-article 20 --model qwen3-4b-q4_k_m
//! ```
//!
//! SQuAD 2.0: each Wikipedia article becomes one text file; answerable questions have gold answer
//! strings, unanswerable ones must come back "not found". Citation precision is measured by the gold
//! answer: a citation is *supported* when its passage contains a gold answer string.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod ocr;
mod set;

use serde::Deserialize;
use wm_core::Backend;
use wm_daemon::{Daemon, Options};
use wm_types::ModelRole;

#[derive(Deserialize)]
struct Squad {
    data: Vec<Article>,
}
#[derive(Deserialize)]
struct Article {
    title: String,
    paragraphs: Vec<Para>,
}
#[derive(Deserialize)]
struct Para {
    context: String,
    qas: Vec<Qa>,
}
#[derive(Deserialize)]
struct Qa {
    question: String,
    #[serde(default)]
    answers: Vec<Gold>,
    is_impossible: bool,
}
#[derive(Deserialize)]
struct Gold {
    text: String,
}

pub(crate) struct Args {
    data: PathBuf,
    models: PathBuf,
    answer_model: String,
    articles: usize,
    per_article: usize,
    seed: u64,
    out: Option<PathBuf>,
    /// Use the reranker (retrieval ordering and citation checks) as well.
    rerank: bool,
    /// Print every unanswerable question that got an answer, and every answerable one that did not.
    verbose: bool,
    /// The document-set evaluation (`eval/questions/*.jsonl` over `eval/data/corpus`) instead of SQuAD.
    set: bool,
    questions: PathBuf,
    corpus: PathBuf,
    /// `dev`, `held` or `all` (the split is a hash of the question id; see `eval/check-questions.py`).
    split: String,
    /// `en`, `vi` or `all`.
    lang: String,
    /// Only these question ids (comma separated), for re-running a few misses.
    only: Vec<String>,
    /// Careful mode off (no final check), to measure what the check changes.
    no_check: bool,
    /// Only index `--corpus` and report throughput and memory (NFR-PERF-04), no questions.
    index_only: bool,
    /// Recognise every file in this folder with Vision and print the character error rate against `<folder>/../scans-truth`
    /// (NFR-QUAL-03). No models needed.
    ocr_cer: Option<PathBuf>,
    /// Ask `--probe-question` in an existing data directory (a copy of someone's profile) and print what
    /// happened at each stage.
    probe: Option<PathBuf>,
    probe_collection: String,
    probe_question: String,
    /// Ask the probe question this many times (NFR-PERF-02: time to the first piece of the draft).
    probe_repeat: usize,
    /// Index this folder into `--probe-collection` first (a throwaway profile for the perf scripts).
    probe_corpus: Option<PathBuf>,
}

fn args() -> Args {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut a = Args {
        data: "eval/data/squad-dev-v2.0.json".into(),
        models: format!("{home}/.wisemann-dev/models").into(),
        answer_model: "qwen3-4b-q4_k_m".into(),
        articles: 5,
        per_article: 20,
        seed: 1,
        out: None,
        rerank: false,
        verbose: false,
        set: false,
        questions: "eval/questions".into(),
        corpus: "eval/data/corpus".into(),
        split: "dev".into(),
        lang: "all".into(),
        only: vec![],
        no_check: false,
        index_only: false,
        ocr_cer: None,
        probe: None,
        probe_collection: String::new(),
        probe_question: String::new(),
        probe_repeat: 1,
        probe_corpus: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().unwrap_or_else(|| usage(&k));
        match k.as_str() {
            "--data" => a.data = v().into(),
            "--models" => a.models = v().into(),
            "--model" => a.answer_model = v(),
            "--articles" => a.articles = v().parse().unwrap_or_else(|_| usage(&k)),
            "--per-article" => a.per_article = v().parse().unwrap_or_else(|_| usage(&k)),
            "--seed" => a.seed = v().parse().unwrap_or_else(|_| usage(&k)),
            "--out" => a.out = Some(v().into()),
            "--rerank" => a.rerank = true,
            "--verbose" => a.verbose = true,
            "--no-check" => a.no_check = true,
            "--index-only" => a.index_only = true,
            "--ocr-cer" => a.ocr_cer = Some(v().into()),
            "--probe" => a.probe = Some(v().into()),
            "--probe-collection" => a.probe_collection = v(),
            "--probe-question" => a.probe_question = v(),
            "--probe-repeat" => a.probe_repeat = v().parse().unwrap_or_else(|_| usage(&k)),
            "--probe-corpus" => a.probe_corpus = Some(v().into()),
            "--set" => a.set = true,
            "--questions" => a.questions = v().into(),
            "--corpus" => a.corpus = v().into(),
            "--split" => a.split = v(),
            "--lang" => a.lang = v(),
            "--only" => a.only = v().split(',').map(str::to_owned).collect(),
            _ => usage(&k),
        }
    }
    a
}

fn usage(bad: &str) -> ! {
    eprintln!("unknown or incomplete option {bad}\nusage: wm-eval [--data F] [--models DIR] [--model ID] [--articles N] [--per-article N] [--seed N] [--out FILE] [--rerank] [--verbose] [--no-check] [--ocr-cer SCANS_DIR] [--set [--questions DIR] [--corpus DIR] [--split dev|held|all] [--lang en|vi|all]]");
    std::process::exit(2);
}

/// Resident memory of this process in MB, from `ps`.
fn rss_mb() -> u64 {
    std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u64>()
                .ok()
        })
        .unwrap_or(0)
        / 1024
}

/// NFR-PERF-04: index a folder with the real embedder and report pages per second, passages and the highest
/// memory seen while it ran. The answer model is registered but never loaded.
async fn index_only(a: &Args) {
    let work = tempfile::tempdir().expect("temp dir");
    let d = open_daemon(a, &work.path().join("data")).await;
    d.collection_create("perf").await.unwrap();
    let before = rss_mb();
    let t = Instant::now();
    d.source_add("perf", a.corpus.to_str().unwrap(), true)
        .await
        .unwrap();
    let mut peak = before;
    // Time until everything is read and embedded, sampling memory as it goes.
    let mut read_done: Option<f64> = None;
    for _ in 0..720_000 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        peak = peak.max(rss_mb());
        if read_done.is_none() {
            let c = d.collection_list().await.unwrap();
            if c.first()
                .is_some_and(|c| c.stats.files > 0 && c.stats.pending == 0)
            {
                read_done = Some(t.elapsed().as_secs_f64());
            }
        }
        if d.is_idle() {
            break;
        }
    }
    let secs = t.elapsed().as_secs_f64();
    let files = d.collection_files("perf", None).await.unwrap();
    let pages: i64 = files.iter().map(|f| f.pages.unwrap_or(1)).sum();
    let passages: i64 = files.iter().map(|f| f.passages).sum();
    let failed = files.iter().filter(|f| f.status != "ok").count();
    println!(
        "indexed {} files ({} not ok), {} pages, {} passages in {:.1}s: {:.1} pages/s, {:.0} passages/s; text read after {:.1}s; memory {} MB before, {} MB highest",
        files.len(), failed, pages, passages, secs,
        pages as f64 / secs, passages as f64 / secs, read_done.unwrap_or(f64::NAN), before, peak
    );
}

/// Ask one question in a copy of a real profile and show the stages (ids and counts; the draft is printed so a
/// removed answer can be understood).
async fn probe(a: &Args, dir: &Path) {
    // With `--probe-corpus` the profile is a throwaway one: register the models from `--models`, as the other
    // modes do. Without it the profile is a copy of a real one and already knows its models.
    let d = if a.probe_corpus.is_some() {
        open_daemon(a, dir).await
    } else {
        Daemon::open_with(
            dir,
            Options {
                dev_auto_approve: false,
                ..Options::default()
            },
        )
        .await
        .expect("daemon")
    };
    if let Some(corpus) = &a.probe_corpus {
        let _ = d.collection_create(&a.probe_collection).await;
        d.source_add(&a.probe_collection, corpus.to_str().unwrap(), true)
            .await
            .unwrap();
        // Everything read and embedded before the first question.
        tokio::time::sleep(Duration::from_millis(500)).await;
        while !d.is_idle() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    let mut firsts = Vec::new();
    for run in 1..=a.probe_repeat.max(1) {
        let loaded_before = d.loaded_models().await > 0;
        let draft = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let first = std::sync::Arc::new(std::sync::Mutex::new(None::<f64>));
        let t = Instant::now();
        let (dr, fr) = (draft.clone(), first.clone());
        let hooks = wm_daemon::AskHooks {
            on_piece: Some(std::sync::Arc::new(move |p: &str| {
                fr.lock().unwrap().get_or_insert(t.elapsed().as_secs_f64());
                dr.lock().unwrap().push_str(p)
            })),
            on_phase: Some(std::sync::Arc::new(
                |name: &'static str, v: serde_json::Value| {
                    let mut v = v;
                    if let Some(o) = v.as_object_mut() {
                        o.remove("files");
                    }
                    println!("PHASE {name} {v}");
                },
            )),
            cancel: None,
        };
        let r = d
            .ask_with(
                &a.probe_collection,
                &a.probe_question,
                None,
                None,
                &wm_types::AskFilter::default(),
                hooks,
            )
            .await;
        // The draft's text is never printed by a repeated run: it is a measurement, not an answer.
        if a.probe_repeat <= 1 {
            println!("DRAFT {:?}", draft.lock().unwrap());
        }
        let first = *first.lock().unwrap();
        if let Some(f) = first {
            firsts.push(f);
        }
        match r {
            Ok(r) => println!(
                "RESULT run={run} models_loaded_before={loaded_before} status={} removed_sentences={} citations={} model={:?} first_piece={} total={:.1}s",
                r.status,
                r.removed_sentences,
                r.citations.len(),
                r.model_id,
                first.map_or("none".into(), |f| format!("{f:.2}s")),
                t.elapsed().as_secs_f32()
            ),
            Err(e) => println!("ERROR {e:?}"),
        }
    }
    if firsts.len() > 1 {
        firsts.sort_by(|x, y| x.total_cmp(y));
        println!(
            "FIRST_PIECE runs={} median={:.2}s min={:.2}s max={:.2}s",
            firsts.len(),
            firsts[firsts.len() / 2],
            firsts[0],
            firsts[firsts.len() - 1]
        );
    }
}

/// Deterministic shuffle so a run can be repeated exactly.
fn shuffle<T>(v: &mut [T], mut seed: u64) {
    for i in (1..v.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        v.swap(i, (seed % (i as u64 + 1)) as usize);
    }
}

pub(crate) fn norm(s: &str) -> String {
    s.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn safe_name(t: &str) -> String {
    t.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect()
}

struct Row {
    impossible: bool,
    /// The topic is not in the indexed documents at all (questions from other articles).
    off_corpus: bool,
    answered: bool,
    citations: usize,
    supported_citations: usize,
    answer_has_gold: bool,
    latency: Duration,
}

#[tokio::main]
async fn main() {
    let a = args();
    if let Some(dir) = &a.ocr_cer {
        ocr::run(dir);
        return;
    }
    if a.index_only {
        index_only(&a).await;
        return;
    }
    if let Some(dir) = &a.probe {
        probe(&a, dir).await;
        return;
    }
    if a.set {
        set::run(&a).await;
        return;
    }
    let raw = std::fs::read(&a.data).unwrap_or_else(|e| {
        eprintln!("{}: {e}\nrun eval/fetch.sh first", a.data.display());
        std::process::exit(2)
    });
    let squad: Squad = serde_json::from_slice(&raw).expect("SQuAD json");

    // The corpus: one file per article, paragraphs separated by blank lines.
    let work = tempfile::tempdir().expect("temp dir");
    let corpus = work.path().join("corpus");
    std::fs::create_dir_all(&corpus).unwrap();
    let arts: Vec<&Article> = squad.data.iter().take(a.articles).collect();
    for art in &arts {
        let body: Vec<&str> = art.paragraphs.iter().map(|p| p.context.as_str()).collect();
        std::fs::write(
            corpus.join(format!("{}.txt", safe_name(&art.title))),
            body.join("\n\n"),
        )
        .unwrap();
    }

    let data = work.path().join("data");
    let d = open_daemon(&a, &data).await;
    d.collection_create("eval").await.unwrap();
    d.source_add("eval", corpus.to_str().unwrap(), true)
        .await
        .unwrap();
    let t = Instant::now();
    wait_idle(&d).await;
    eprintln!(
        "indexed and embedded {} articles in {:.1}s",
        arts.len(),
        t.elapsed().as_secs_f32()
    );

    // Questions: per article, half answerable and half not, sampled with the seed.
    let mut rows: Vec<Row> = vec![];
    for (ai, art) in arts.iter().enumerate() {
        let (mut ans, mut imp): (Vec<&Qa>, Vec<&Qa>) = (vec![], vec![]);
        for q in art.paragraphs.iter().flat_map(|p| &p.qas) {
            if q.is_impossible {
                imp.push(q)
            } else {
                ans.push(q)
            }
        }
        shuffle(&mut ans, a.seed + ai as u64 * 7 + 1);
        shuffle(&mut imp, a.seed + ai as u64 * 7 + 2);
        let half = a.per_article / 2;
        let picks: Vec<&Qa> = ans
            .into_iter()
            .take(half)
            .chain(imp.into_iter().take(a.per_article - half))
            .collect();
        for q in picks {
            let t = Instant::now();
            let r = d
                .ask("eval", &q.question, None, Some(&a.answer_model))
                .await;
            let latency = t.elapsed();
            let Ok(mut r) = r else {
                eprintln!("error on {:?}: {:?}", q.question, r.err());
                continue;
            };
            // Counted per cited passage, as before 0.2.4 (two numbers can stand for two places in one passage).
            let mut seen = std::collections::HashSet::new();
            r.citations.retain(|c| seen.insert(c.passage_id.clone()));
            if a.verbose && (q.is_impossible == (r.status == "complete")) {
                eprintln!(
                    "MISS impossible={} q={:?}\n   status={} answer={:?} gold={:?}",
                    q.is_impossible,
                    q.question,
                    r.status,
                    r.text,
                    q.answers.iter().map(|g| &g.text).collect::<Vec<_>>()
                );
            }
            let golds: Vec<String> = q.answers.iter().map(|g| norm(&g.text)).collect();
            let supported = r
                .citations
                .iter()
                .filter(|c| golds.iter().any(|g| norm(&c.text).contains(g)))
                .count();
            rows.push(Row {
                impossible: q.is_impossible,
                off_corpus: false,
                answered: r.status == "complete",
                citations: r.citations.len(),
                supported_citations: supported,
                answer_has_gold: golds.iter().any(|g| norm(&r.text).contains(g)),
                latency,
            });
        }
        eprintln!(
            "article {}/{}: {} questions so far",
            ai + 1,
            arts.len(),
            rows.len()
        );
    }
    // Off-corpus: answerable questions from articles that were NOT indexed. Nothing in the collection
    // can answer them, so every one must come back "not found".
    let mut off: Vec<&Qa> = squad
        .data
        .iter()
        .skip(a.articles)
        .flat_map(|art| art.paragraphs.iter().flat_map(|p| &p.qas))
        .filter(|q| !q.is_impossible)
        .collect();
    shuffle(&mut off, a.seed + 99);
    for q in off.into_iter().take(a.articles * a.per_article / 2) {
        let t = Instant::now();
        let Ok(r) = d
            .ask("eval", &q.question, None, Some(&a.answer_model))
            .await
        else {
            continue;
        };
        if a.verbose && r.status == "complete" {
            eprintln!("MISS off-corpus q={:?}\n   answer={:?}", q.question, r.text);
        }
        rows.push(Row {
            impossible: true,
            off_corpus: true,
            answered: r.status == "complete",
            citations: 0,
            supported_citations: 0,
            answer_has_gold: false,
            latency: t.elapsed(),
        });
    }
    report(&a, &rows);
}

/// A fresh daemon whose models are symlinks to the dev models.
pub(crate) async fn open_daemon(a: &Args, data: &Path) -> std::sync::Arc<Daemon> {
    std::fs::create_dir_all(data.join("models")).unwrap();
    if a.no_check {
        std::fs::write(data.join("settings.json"), r#"{"careful": false}"#).unwrap();
    }
    let d = Daemon::open_with(
        data,
        Options {
            dev_auto_approve: false,
            ..Options::default()
        },
    )
    .await
    .expect("daemon");
    // `--rerank` really installs the reranker (it used to only be echoed into the results file), so the
    // measured pipeline is the one the app runs.
    let mut models = vec![
        ("bge-m3-q8_0", ModelRole::Embed),
        (a.answer_model.as_str(), ModelRole::Answer),
    ];
    if a.rerank {
        models.push(("bge-reranker-v2-m3-q8_0", ModelRole::Rerank));
    }
    for (id, role) in models {
        let src = a.models.join(format!("{id}.gguf"));
        assert!(
            src.exists(),
            "{} not found; download it first",
            src.display()
        );
        let dest = data.join("models").join(format!("{id}.gguf"));
        std::os::unix::fs::symlink(&src, &dest).unwrap();
        let size = std::fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
        d.store()
            .upsert_model(id, role, size, "x", "ready")
            .await
            .unwrap();
        d.store()
            .set_model_status(id, "ready", dest.to_str(), None)
            .await
            .unwrap();
    }
    d
}

pub(crate) async fn wait_idle(d: &Daemon) {
    for _ in 0..24000 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if d.is_idle() {
            return;
        }
    }
    panic!("indexing did not finish");
}

fn pct(n: usize, of: usize) -> f64 {
    if of == 0 {
        0.0
    } else {
        100.0 * n as f64 / of as f64
    }
}

fn report(a: &Args, rows: &[Row]) {
    let off: Vec<&Row> = rows.iter().filter(|r| r.off_corpus).collect();
    let off_nf = off.iter().filter(|r| !r.answered).count();
    let imp: Vec<&Row> = rows
        .iter()
        .filter(|r| r.impossible && !r.off_corpus)
        .collect();
    let ans: Vec<&Row> = rows.iter().filter(|r| !r.impossible).collect();
    let not_found = imp.iter().filter(|r| !r.answered).count();
    let answered = ans.iter().filter(|r| r.answered).count();
    let cites: usize = rows.iter().map(|r| r.citations).sum();
    let supported: usize = rows.iter().map(|r| r.supported_citations).sum();
    let cites_ans: usize = ans.iter().map(|r| r.citations).sum();
    let supported_ans: usize = ans.iter().map(|r| r.supported_citations).sum();
    let with_gold = ans
        .iter()
        .filter(|r| r.answered && r.answer_has_gold)
        .count();
    let mut lat: Vec<f64> = rows.iter().map(|r| r.latency.as_secs_f64()).collect();
    lat.sort_by(f64::total_cmp);
    let p = |q: f64| {
        lat.get(((lat.len() as f64 * q) as usize).min(lat.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0)
    };

    let report = serde_json::json!({
        "dataset": "SQuAD 2.0 dev", "answer_model": a.answer_model, "rerank": a.rerank, "articles": a.articles, "per_article": a.per_article, "seed": a.seed,
        "questions": rows.len(), "answerable": ans.len(), "unanswerable": imp.len(),
        "not_found_correctness_pct_adversarial": pct(not_found, imp.len()),
        "not_found_correctness_pct_off_corpus": pct(off_nf, off.len()),
        "off_corpus_questions": off.len(),
        "answerable_answered_pct": pct(answered, ans.len()),
        "answerable_answer_contains_gold_pct": pct(with_gold, ans.len()),
        "citation_precision_pct_answerable": pct(supported_ans, cites_ans),
        "citations_total": cites, "citations_supported": supported,
        "latency_s": { "median": p(0.5), "p95": p(0.95) },
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    println!(
        "\nNFR-QUAL-02 not-found, topic absent from the documents: {:.1}% of {} (target 90)\nnot-found, SQuAD adversarial (plausible but unanswerable): {:.1}% of {}\nNFR-QUAL-01 citation precision:    {:.1}% of {} citations on answerable questions (target 95)\nanswered {:.1}% of {} answerable; answer text contains a gold answer in {:.1}%\nlatency median {:.1}s, p95 {:.1}s",
        pct(off_nf, off.len()), off.len(), pct(not_found, imp.len()), imp.len(), pct(supported_ans, cites_ans), cites_ans,
        pct(answered, ans.len()), ans.len(), pct(with_gold, ans.len()), p(0.5), p(0.95)
    );
    if let Some(out) = &a.out {
        if let Some(dir) = Path::new(out).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(out, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
}
