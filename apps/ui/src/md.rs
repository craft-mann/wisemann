//! Markdown passages in the Sources panel. A passage from a `.md` file is stored as the Markdown it was
//! written in, so tables, lists and code show as intended, with the sentence the answer rests on highlighted.
//!
//! The document is untrusted: raw HTML in it is shown as text, never as markup; links and images keep their
//! text but lose their targets, so nothing in a passage can navigate the window or fetch anything.

use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag, TagEnd};

/// Whether a source file is Markdown, judged by its name.
pub fn is_markdown(file_name: &str) -> bool {
    let n = file_name.to_ascii_lowercase();
    n.ends_with(".md") || n.ends_with(".markdown") || n.ends_with(".mdx")
}

fn byte_of(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(b, _)| b)
}

/// Push `t` (which came from source bytes `range`), wrapping the part inside `hl` in `<mark>`.
fn push_text<'a>(
    out: &mut Vec<Event<'a>>,
    t: CowStr<'a>,
    range: std::ops::Range<usize>,
    hl: (usize, usize),
) {
    let (from, to) = (range.start.max(hl.0), range.end.min(hl.1));
    if from >= to {
        out.push(Event::Text(t));
    } else if t.len() == range.len() {
        // The text is the source slice: split exactly at the highlight.
        let (a, b) = (from - range.start, to - range.start);
        if a > 0 {
            out.push(Event::Text(CowStr::from(t[..a].to_owned())));
        }
        out.push(Event::InlineHtml(CowStr::Borrowed("<mark>")));
        out.push(Event::Text(CowStr::from(t[a..b].to_owned())));
        out.push(Event::InlineHtml(CowStr::Borrowed("</mark>")));
        if b < t.len() {
            out.push(Event::Text(CowStr::from(t[b..].to_owned())));
        }
    } else {
        // Escapes or entities changed the text: highlight the whole piece.
        out.push(Event::InlineHtml(CowStr::Borrowed("<mark>")));
        out.push(Event::Text(t));
        out.push(Event::InlineHtml(CowStr::Borrowed("</mark>")));
    }
}

/// The passage as safe HTML, with characters `span.0..span.1` (offsets into `text`, in characters) highlighted.
pub fn render(text: &str, span: (usize, usize)) -> String {
    let hl = (byte_of(text, span.0), byte_of(text, span.1));
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events: Vec<Event> = vec![];
    for (ev, range) in Parser::new_ext(text, opts).into_offset_iter() {
        match ev {
            // Raw HTML becomes text (escaped when written out), keeping the highlight.
            Event::Html(t) | Event::InlineHtml(t) => push_text(&mut events, t, range, hl),
            Event::Text(t) => push_text(&mut events, t, range, hl),
            Event::Code(t) => {
                let inside = range.start < hl.1 && range.end > hl.0;
                if inside {
                    events.push(Event::InlineHtml(CowStr::Borrowed("<mark>")));
                }
                events.push(Event::Code(t));
                if inside {
                    events.push(Event::InlineHtml(CowStr::Borrowed("</mark>")));
                }
            }
            Event::Start(Tag::Link { .. } | Tag::Image { .. })
            | Event::End(TagEnd::Link | TagEnd::Image) => {}
            other => events.push(other),
        }
    }
    let mut out = String::new();
    html::push_html(&mut out, events.into_iter());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_files_are_recognised_by_name() {
        assert!(is_markdown("audio-roadmap.md") && is_markdown("NOTES.MARKDOWN"));
        assert!(!is_markdown("handbook.pdf") && !is_markdown("readme.txt"));
    }

    #[test]
    fn tables_render_as_tables_with_the_highlight_in_the_right_cell() {
        let text = "| Release | Theme |\n| --- | --- |\n| 0.3.9 | Faster and cleaner audio |";
        let start = text.find("Faster").unwrap();
        let end = start + "Faster and cleaner audio".len();
        let html = render(text, (start, end));
        assert!(
            html.contains("<table>") && html.contains("<th>Release</th>"),
            "{html}"
        );
        assert!(
            html.contains("<td>0.3.9</td>"),
            "the version number stays whole: {html}"
        );
        assert!(
            html.contains("<td><mark>Faster and cleaner audio</mark></td>"),
            "{html}"
        );
    }

    #[test]
    fn highlight_offsets_count_characters_not_bytes() {
        let text = "Điều 5: nghỉ phép 25 ngày mỗi năm.";
        let start = text.chars().position(|c| c == '2').unwrap();
        let html = render(text, (start, start + 2));
        assert!(html.contains("<mark>25</mark>"), "{html}");
    }

    #[test]
    fn a_document_cannot_inject_markup_or_links() {
        let text = "Hello <script>alert(1)</script> [click](https://evil.example) ![x](https://evil.example/a.png) <img src=x onerror=alert(1)>";
        let html = render(text, (0, 0));
        assert!(
            !html.contains("<script") && !html.contains("<img"),
            "{html}"
        );
        assert!(html.contains("&lt;script&gt;"), "shown as text: {html}");
        assert!(
            !html.contains("<a ") && !html.contains("<img") && !html.contains("href="),
            "no links or images: {html}"
        );
        assert!(html.contains("click"), "the link text is kept: {html}");
    }
}
