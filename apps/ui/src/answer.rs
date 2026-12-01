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
}
