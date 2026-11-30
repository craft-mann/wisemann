//! Spike S3, generation half: the real answer model on Metal. Skipped when the model file is absent
//! (`wisemann model download qwen3-4b-q4_k_m`; or set WISEMANN_TEST_ANSWER_MODEL).

use std::path::PathBuf;

use wm_engine_llama::Generator;

fn model() -> Option<PathBuf> {
    let p = std::env::var_os("WISEMANN_TEST_ANSWER_MODEL")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".wisemann-dev/models/qwen3-4b-q4_k_m.gguf"))
        })?;
    p.exists().then_some(p)
}

const SYSTEM: &str = "You answer only from the numbered passages. After every sentence that states a fact, add the number of the passage that supports it, like [2]. If the passages don't answer the question, reply exactly NOT_FOUND. Answer in English. Be concise. /no_think\n\n[1] handbook.pdf · page 2\nEmployees receive twenty five days of annual leave. Remote work needs manager approval.\n\n[2] contract.docx\nEither party may terminate with thirty days written notice.\n";

#[test]
fn answers_with_citations_streams_and_says_not_found() {
    let Some(path) = model() else {
        eprintln!("SKIPPED: qwen3-4b-q4_k_m.gguf not found; see the header of this test");
        return;
    };
    let g = Generator::load(&path, 4096).expect("loads");

    let mut streamed = String::new();
    let out = g
        .generate(
            &[
                ("system", SYSTEM),
                ("user", "How many days of annual leave do employees get?"),
            ],
            200,
            |p| {
                streamed.push_str(p);
                true
            },
        )
        .expect("generates");
    println!(
        "ANSWER: {}\n{} tokens, {:.1} tok/s",
        out.text, out.new_tokens, out.tokens_per_second
    );
    assert_eq!(streamed, out.text, "pieces add up to the text");
    assert!(
        out.text.contains("25") || out.text.to_lowercase().contains("twenty"),
        "{}",
        out.text
    );
    assert!(
        out.text.contains("[1]"),
        "cites the leave passage: {}",
        out.text
    );

    let nf = g
        .generate(
            &[
                ("system", SYSTEM),
                ("user", "What is the company's parking policy?"),
            ],
            100,
            |_| true,
        )
        .expect("generates");
    println!("NOT FOUND CASE: {}", nf.text);
    assert!(nf.text.contains("NOT_FOUND"), "{}", nf.text);

    // Stop works: the callback returning false ends generation within a token or two.
    let mut n = 0;
    let stopped = g
        .generate(&[("user", "Write a long story about owls.")], 500, |_| {
            n += 1;
            n < 5
        })
        .expect("generates");
    assert!(
        !stopped.finished && stopped.new_tokens <= 6,
        "stopped after {} tokens",
        stopped.new_tokens
    );
}
