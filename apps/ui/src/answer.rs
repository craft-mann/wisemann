//! Pure helpers for showing an answer: where the `[n]` markers are, and which part of a passage to
//! highlight. No DOM here, so they are unit-tested natively.

/// A piece of answer text: words, or a citation marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seg {
    Text(String),
    Cite(u32),
}

/// Split `text` at `[n]` markers (`[1]`, `[12]`). Anything else in brackets stays text.
pub fn segments(text: &str) -> Vec<Seg> {
    let mut out = vec![];
    let mut buf = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let (before, tail) = rest.split_at(open);
        let close = tail.find(']');
        let n = close
            .and_then(|c| tail[1..c].parse::<u32>().ok())
            .filter(|_| close.is_some_and(|c| c > 1 && c <= 4));
        match (n, close) {
            (Some(n), Some(c)) => {
                buf.push_str(before);
                // "claim [1]" reads better as "claim" + chip: drop the space before the marker.
                let trimmed = buf.trim_end_matches(' ').to_owned();
                if !trimmed.is_empty() {
                    out.push(Seg::Text(trimmed));
                }
                buf.clear();
                out.push(Seg::Cite(n));
                rest = &tail[c + 1..];
                // Keep one space between a chip and the words after it.
                if !rest.is_empty()
                    && !rest.starts_with(|c: char| c.is_whitespace() || ".,;:".contains(c))
                {
                    buf.push(' ');
                }
            }
            _ => {
                buf.push_str(before);
                buf.push('[');
                rest = &tail[1..];
            }
        }
    }
    buf.push_str(rest);
    if !buf.is_empty() {
        out.push(Seg::Text(buf));
    }
    out
}

/// The passage split around the cited span (character offsets, clamped): before, cited, after.
pub fn excerpt(text: &str, start: u32, end: u32) -> (String, String, String) {
    let chars: Vec<char> = text.chars().collect();
    let s = (start as usize).min(chars.len());
    let e = (end as usize).clamp(s, chars.len());
    let take = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    (take(0, s), take(s, e), take(e, chars.len()))
}

/// An answer as Markdown with footnote citations (FR-ASK-11): the question as a heading, the text with `[^n]`
/// markers, and one footnote per source giving its file name, full path and location.
pub fn answer_markdown(question: &str, text: &str, sources: &[wm_types::SourceCard]) -> String {
    let mut body = String::new();
    for seg in segments(text) {
        match seg {
            Seg::Text(t) => body.push_str(&t),
            Seg::Cite(n) => body.push_str(&format!("[^{n}]")),
        }
    }
    let mut out = format!("# {}\n\n{}\n", question.trim(), body.trim());
    if !sources.is_empty() {
        out.push('\n');
        for c in sources {
            let loc = match (c.page, c.section.as_deref()) {
                (Some(p), _) => format!(", page {p}"),
                (None, Some(s)) => format!(", {s}"),
                _ => String::new(),
            };
            out.push_str(&format!(
                "[^{}]: {} (`{}`){}\n",
                c.n, c.file_name, c.path, loc
            ));
        }
    }
    out
}

/// The part of the model's draft that is worth showing while it streams: `<think>...</think>` blocks removed
/// (the model may emit an empty one, or reason inside one), an unfinished block hides everything after it,
/// and a tag still being written ("<thi") never flashes on screen.
pub fn visible_draft(raw: &str) -> String {
    const OPEN: &str = "<think>";
    const CLOSE: &str = "</think>";
    let mut out = String::new();
    let mut rest = raw;
    while let Some(i) = rest.find(OPEN) {
        out.push_str(&rest[..i]);
        match rest[i..].find(CLOSE) {
            Some(j) => rest = &rest[i + j + CLOSE.len()..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    if let Some(i) = out.rfind('<') {
        if OPEN.starts_with(&out[i..]) {
            out.truncate(i);
        }
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_become_chips_and_other_brackets_stay_text() {
        assert_eq!(
            segments("Employees get 25 days [1]. Managers approve [2][3]."),
            vec![
                Seg::Text("Employees get 25 days".into()),
                Seg::Cite(1),
                Seg::Text(". Managers approve".into()),
                Seg::Cite(2),
                Seg::Cite(3),
                Seg::Text(".".into()),
            ]
        );
        assert_eq!(
            segments("See [the policy] and [x]"),
            vec![Seg::Text("See [the policy] and [x]".into())]
        );
        assert!(segments("").is_empty());
    }

    #[test]
    fn excerpts_use_characters_not_bytes_and_clamp() {
        let (a, b, c) = excerpt("Nghỉ phép 25 ngày mỗi năm", 10, 12);
        assert_eq!(
            (a.as_str(), b.as_str(), c.as_str()),
            ("Nghỉ phép ", "25", " ngày mỗi năm")
        );
        let (a, b, c) = excerpt("short", 3, 99);
        assert_eq!((a.as_str(), b.as_str(), c.as_str()), ("sho", "rt", ""));
    }

    #[test]
    fn the_draft_hides_thinking_blocks_and_half_written_tags() {
        assert_eq!(
            visible_draft("<think>\n\n</think>\n\nEmployees receive 25 days [1]."),
            "Employees receive 25 days [1]."
        );
        // Reasoning inside a block is never shown, finished or not.
        assert_eq!(visible_draft("<think>let me check the passages"), "");
        assert_eq!(
            visible_draft("<think>hmm</think>Answer so far"),
            "Answer so far"
        );
        // A tag arriving piece by piece does not flash.
        for part in ["<", "<t", "<thi", "<think"] {
            assert_eq!(visible_draft(part), "", "{part}");
        }
        assert_eq!(visible_draft("Ted Pham: 7 years <thi"), "Ted Pham: 7 years");
        // Ordinary angle brackets in an answer stay.
        assert_eq!(
            visible_draft("Salary < 5000 and x<y"),
            "Salary < 5000 and x<y"
        );
    }

    #[test]
    fn the_markdown_export_has_footnotes_with_paths_and_locations() {
        let card =
            |n: u32, name: &str, page: Option<u32>, section: Option<&str>| wm_types::SourceCard {
                n,
                passage_id: format!("p{n}"),
                path: format!("/docs/{name}"),
                file_name: name.into(),
                page,
                section: section.map(Into::into),
                text: String::new(),
                span_start: 0,
                span_end: 0,
                verified: true,
                file_changed: false,
                recognised: false,
            };
        let md = answer_markdown(
            "How many days of leave?",
            "Employees get 25 days [1]. Unused days carry over [2][3].",
            &[
                card(1, "handbook.pdf", Some(12), None),
                card(2, "policy.docx", None, Some("Leave")),
                card(3, "notes.md", None, None),
            ],
        );
        assert!(
            md.starts_with("# How many days of leave?\n\nEmployees get 25 days[^1]."),
            "{md}"
        );
        assert!(md.contains("[^2][^3]"), "{md}");
        assert!(
            md.contains("[^1]: handbook.pdf (`/docs/handbook.pdf`), page 12"),
            "{md}"
        );
        assert!(
            md.contains("[^2]: policy.docx (`/docs/policy.docx`), Leave"),
            "{md}"
        );
        assert!(md.contains("[^3]: notes.md (`/docs/notes.md`)\n"), "{md}");
    }
}
