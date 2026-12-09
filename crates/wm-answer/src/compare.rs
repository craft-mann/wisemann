//! "Compare side by side" (FR-CMP-01/02): the prompt, the tolerant reading of the model's JSON, and the check
//! that keeps only what the cited passages support. Pure functions, like the rest of this crate.
//!
//! The model proposes a summary, an aspect table and which passage a later document deletes or replaces.
//! Nothing it proposes is shown unless the passage it points at supports it: a cell that fails is dropped
//! (the column simply has nothing for that aspect), and a summary that fails is left out.

use serde_json::Value;
use wm_store::PassageRef;
use wm_types::{CompareCell, CompareColumn, CompareRow, Comparison};

use crate::{
    label, question_language, strip_thinking, support_score, verify, Lexical, Scorer, Status,
};

/// Two or three columns fit side by side.
pub const MAX_COLUMNS: usize = 3;

/// The chat messages that ask the model for a comparison of `passages` (numbered from 1).
pub fn build_messages(question: &str, passages: &[PassageRef]) -> Vec<(String, String)> {
    let mut system = format!(
        "You compare numbered passages from different documents. Reply with JSON only, no other text, in \
exactly this shape: {{\"title\": string, \"summary\": string, \"aspects\": [{{\"aspect\": string, \"cells\": \
[{{\"n\": number, \"value\": string}}]}}], \"superseded\": [{{\"n\": number, \"by\": number}}]}}. \
Use only the passages. \"summary\" is one sentence that ends with the numbers of the passages it rests on, \
like [1][2]. Give 3 to 5 aspects, each a short label. A cell's \"value\" is a short phrase taken from passage \
\"n\"; leave the cell out when that passage says nothing about the aspect. \"superseded\" lists a passage \"n\" \
whose text another passage \"by\" deletes, replaces or amends; leave it empty if none. Write in {}. /no_think\n\n",
        question_language(question)
    );
    for (i, p) in passages.iter().enumerate() {
        system.push_str(&format!("[{}] {}\n{}\n\n", i + 1, label(p), p.text));
    }
    vec![
        ("system".to_owned(), system),
        (
            "user".to_owned(),
            format!("Compare these passages for the question: {question}"),
        ),
    ]
}

/// What the model proposed, read leniently.
#[derive(Debug, Default, PartialEq)]
pub struct Proposal {
    pub title: String,
    pub summary: String,
    /// (aspect, [(column, value)])
    pub aspects: Vec<(String, Vec<(u32, String)>)>,
    /// (column, replaced by column)
    pub superseded: Vec<(u32, u32)>,
}

fn number(v: &Value) -> Option<u32> {
    v.as_u64().map(|n| n as u32).or_else(|| {
        v.as_str()
            .and_then(|s| s.trim().trim_matches(['[', ']']).parse().ok())
    })
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_owned(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Read the model's reply: the JSON object inside it, wherever it sits (after a think block, inside a code
/// fence). `None` when there is no usable JSON, so the caller can ask again.
pub fn parse(reply: &str) -> Option<Proposal> {
    let reply = strip_thinking(reply);
    let (a, b) = (reply.find('{')?, reply.rfind('}')?);
    if b <= a {
        return None;
    }
    let v: Value = serde_json::from_str(&reply[a..=b]).ok()?;
    let mut out = Proposal {
        title: v.get("title").map(text).unwrap_or_default(),
        summary: v.get("summary").map(text).unwrap_or_default(),
        ..Proposal::default()
    };
    for asp in v
        .get("aspects")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = asp.get("aspect").map(text).unwrap_or_default();
        let cells: Vec<(u32, String)> = asp
            .get("cells")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|c| Some((number(c.get("n")?)?, text(c.get("value")?))))
            .filter(|(_, t)| !t.is_empty())
            .collect();
        if !name.is_empty() && !cells.is_empty() {
            out.aspects.push((name, cells));
        }
    }
    for sup in v
        .get("superseded")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let (Some(n), Some(by)) = (
            sup.get("n").and_then(number),
            sup.get("by").and_then(number),
        ) {
            out.superseded.push((n, by));
        }
    }
    (!out.summary.is_empty() || !out.aspects.is_empty()).then_some(out)
}

/// Words that say a passage removes or changes something said elsewhere.
const CHANGE_WORDS: [&str; 14] = [
    "delet",
    "remov",
    "replac",
    "supersed",
    "amend",
    "no longer",
    "revok",
    "repeal",
    "instead of",
    "thay thế",
    "xóa",
    "bãi bỏ",
    "sửa đổi",
    "hủy",
];

/// Check a proposal against the passages (numbered from 1, in order) and build the comparison.
/// `spans[i]` is the highlighted sentence of passage `i + 1`, as character offsets.
pub fn verify_proposal(
    proposal: &Proposal,
    passages: &[PassageRef],
    spans: &[(usize, usize)],
    scorer: &dyn Scorer,
    threshold: f32,
) -> Comparison {
    let k = passages.len();
    let mut removed = 0u32;

    let mut rows = vec![];
    for (aspect, cells) in &proposal.aspects {
        let mut kept: Vec<CompareCell> = vec![];
        for (n, value) in cells {
            let idx = *n as usize;
            if idx == 0 || idx > k || kept.iter().any(|c| c.n == *n) {
                continue;
            }
            if support_score(scorer, value, &passages[idx - 1], threshold) >= threshold {
                kept.push(CompareCell {
                    n: *n,
                    text: value.clone(),
                });
            } else {
                removed += 1;
            }
        }
        if !kept.is_empty() {
            kept.sort_by_key(|c| c.n);
            rows.push(CompareRow {
                aspect: aspect.clone(),
                cells: kept,
            });
        }
    }

    // The summary is held to the same rule as any answer: every sentence cites a passage that supports it.
    let summary = if proposal.summary.is_empty() {
        String::new()
    } else {
        let v = verify(&proposal.summary, passages, scorer, threshold, true);
        removed += v.removed_sentences as u32;
        match v.status {
            Status::Complete => v.text,
            Status::NotFound => String::new(),
        }
    };

    // A passage is shown struck through only when the later one really talks about removing or changing
    // something and overlaps it.
    let mut superseded: Vec<Option<u32>> = vec![None; k];
    for (n, by) in &proposal.superseded {
        let (i, j) = (*n as usize, *by as usize);
        if i == 0 || i > k || j == 0 || j > k || i == j || superseded[i - 1].is_some() {
            continue;
        }
        let later = passages[j - 1].text.to_lowercase();
        let says_change = CHANGE_WORDS.iter().any(|w| later.contains(w));
        let overlap = Lexical.support(&passages[i - 1].text, &passages[j - 1].text);
        if says_change && overlap >= 0.1 {
            superseded[i - 1] = Some(*by);
        } else {
            removed += 1;
        }
    }

    let columns = passages
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (a, b) = spans.get(i).copied().unwrap_or((0, 0));
            CompareColumn {
                n: i as u32 + 1,
                passage_id: p.id.clone(),
                file_name: std::path::Path::new(&p.path)
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or(&p.path)
                    .to_owned(),
                page: p.page,
                section: p.section.clone(),
                text: p.text.clone(),
                span_start: a as u32,
                span_end: b as u32,
                superseded_by: superseded[i],
                recognised: p.recognised,
            }
        })
        .collect();

    Comparison {
        message_id: String::new(),
        title: proposal.title.chars().take(120).collect(),
        summary,
        columns,
        rows,
        removed,
        model_id: None,
        latency_ms: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(id: &str, path: &str, text: &str) -> PassageRef {
        PassageRef {
            id: id.into(),
            file_id: id.into(),
            path: path.into(),
            file_sha256: "x".into(),
            page: Some(1),
            section: None,
            char_start: 0,
            char_end: text.len(),
            text: text.into(),
            recognised: false,
        }
    }

    fn contracts() -> Vec<PassageRef> {
        vec![
            passage("a", "/docs/Acme_Supply_2024.pdf", "9.2 The limitations in clause 9.1 shall not apply to losses arising from a breach of the data protection obligations, which shall be recoverable in full."),
            passage("b", "/docs/Northwind_SaaS_Terms.docx", "12.4 Each party's total liability shall not exceed the fees paid in the twelve months before the claim."),
            passage("c", "/docs/Northwind_Amendment_2025.pdf", "Clause 12.4 of the Terms is deleted in its entirety by this amendment, March 2025."),
        ]
    }

    #[test]
    fn the_json_is_found_wherever_the_model_put_it() {
        let reply = "<think>\n\n</think>\n```json\n{\"title\": \"Liability\", \"summary\": \"Both differ [1][2].\", \"aspects\": [{\"aspect\": \"Cap\", \"cells\": [{\"n\": 1, \"value\": \"none\"}, {\"n\": \"2\", \"value\": \"fees paid\"}]}], \"superseded\": [{\"n\": 2, \"by\": 3}]}\n```";
        let p = parse(reply).unwrap();
        assert_eq!(p.title, "Liability");
        assert_eq!(
            p.aspects[0].1,
            vec![(1, "none".to_owned()), (2, "fees paid".to_owned())]
        );
        assert_eq!(p.superseded, vec![(2, 3)]);
        assert!(parse("I cannot compare these.").is_none());
        assert!(parse("{ not json }").is_none());
    }

    #[test]
    fn only_cells_the_passage_supports_survive() {
        let proposal = Proposal {
            title: "Liability".into(),
            summary: "Acme excludes data protection losses from its cap [1].".into(),
            aspects: vec![
                ("Data protection".into(), vec![(1, "losses from a breach of the data protection obligations are recoverable in full".into())]),
                ("Cap".into(), vec![(2, "fees paid in the twelve months before the claim".into()), (1, "ten million euros".into())]),
            ],
            superseded: vec![],
        };
        let c = verify_proposal(
            &proposal,
            &contracts()[..2],
            &[(0, 20), (0, 30)],
            &Lexical,
            0.5,
        );
        assert_eq!(c.columns.len(), 2);
        assert_eq!(c.rows.len(), 2);
        let cap = c.rows.iter().find(|r| r.aspect == "Cap").unwrap();
        assert_eq!(
            cap.cells.len(),
            1,
            "the invented Acme figure was dropped: {cap:?}"
        );
        assert_eq!(cap.cells[0].n, 2);
        assert!(c.removed >= 1);
        assert!(c.summary.contains("[1]"), "{}", c.summary);
    }

    #[test]
    fn an_unsupported_summary_is_left_out_not_invented() {
        let proposal = Proposal {
            summary: "Both contracts cap liability at one million euros [1][2].".into(),
            aspects: vec![],
            ..Proposal::default()
        };
        let c = verify_proposal(&proposal, &contracts()[..2], &[], &Lexical, 0.6);
        assert!(c.summary.is_empty(), "{}", c.summary);
        assert!(c.removed >= 1);
    }

    #[test]
    fn text_deleted_by_a_later_document_is_marked_but_only_when_that_document_says_so() {
        let proposal = Proposal {
            summary: String::new(),
            aspects: vec![],
            superseded: vec![(2, 3), (1, 2)],
            ..Proposal::default()
        };
        let c = verify_proposal(&proposal, &contracts(), &[], &Lexical, 0.5);
        assert_eq!(
            c.columns[1].superseded_by,
            Some(3),
            "12.4 is deleted by the amendment"
        );
        assert_eq!(
            c.columns[0].superseded_by, None,
            "passage 2 does not talk about removing passage 1"
        );
        assert_eq!(c.removed, 1);
    }

    #[test]
    fn the_prompt_numbers_the_passages_and_asks_for_json_only() {
        let m = build_messages("Compare the liability clauses", &contracts());
        assert!(
            m[0].1.contains("[1] Acme_Supply_2024.pdf")
                && m[0].1.contains("[3] Northwind_Amendment_2025.pdf")
        );
        assert!(m[0].1.contains("JSON only"));
        assert!(m[1].1.contains("liability clauses"));
    }
}
