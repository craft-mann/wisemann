use crate::parse::Block;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub text: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    /// Character offsets into the file's text (blocks joined by a blank line).
    pub char_start: usize,
    pub char_end: usize,
    pub token_count: usize,
    /// The text came from text recognition (a scan), so it may contain mistakes (FR-COL-08).
    pub recognised: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ChunkOptions {
    /// Target size in words (about 1.3 tokens each for English).
    pub target_words: usize,
    /// Words repeated at the start of the next chunk of the same run, so a sentence on the boundary is
    /// whole in at least one chunk.
    pub overlap_words: usize,
}

impl Default for ChunkOptions {
    fn default() -> Self {
        ChunkOptions {
            target_words: 220,
            overlap_words: 33,
        }
    }
}

/// Split blocks into passages. A passage never crosses a page, slide or section, so its citation
/// location is exact. Small neighbouring blocks on the same page and section are merged.
pub fn chunk(blocks: &[Block], opts: ChunkOptions) -> Vec<Chunk> {
    // Offsets in the joined text; separator is two characters.
    let mut base = 0usize;
    let mut out: Vec<Chunk> = vec![];
    let mut run: Vec<(&str, usize, usize)> = vec![]; // word, char_start, char_end
    let mut run_key: Option<(Option<u32>, Option<String>, bool)> = None;
    let mut run_md = false;
    // The file's text as the offsets see it (blocks joined by a blank line). Markdown passages are cut from
    // it as they are, so their line breaks survive; every other format is whitespace-normalised.
    let joined: Vec<char> = if blocks.iter().any(|b| b.markdown) {
        blocks
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
            .chars()
            .collect()
    } else {
        vec![]
    };

    let flush = |run: &mut Vec<(&str, usize, usize)>,
                 key: &Option<(Option<u32>, Option<String>, bool)>,
                 md: bool,
                 out: &mut Vec<Chunk>| {
        let Some((page, section, recognised)) = key else {
            return;
        };
        let step = opts.target_words.saturating_sub(opts.overlap_words).max(1);
        let mut i = 0;
        while i < run.len() {
            let end = (i + opts.target_words).min(run.len());
            let slice = &run[i..end];
            let text = if md {
                joined[slice[0].1..slice[slice.len() - 1].2]
                    .iter()
                    .collect::<String>()
            } else {
                slice.iter().map(|w| w.0).collect::<Vec<_>>().join(" ")
            };
            out.push(Chunk {
                token_count: (slice.len() as f32 * 1.3).ceil() as usize,
                text,
                page: *page,
                section: section.clone(),
                char_start: slice[0].1,
                char_end: slice[slice.len() - 1].2,
                recognised: *recognised,
            });
            if end == run.len() {
                break;
            }
            i += step;
        }
        run.clear();
    };

    for b in blocks {
        let key = (b.page, b.section.clone(), b.recognised);
        if run_key.as_ref() != Some(&key) {
            flush(&mut run, &run_key, run_md, &mut out);
            run_key = Some(key);
        }
        run_md = b.markdown;
        let mut pos = base;
        for w in b.text.split_inclusive(char::is_whitespace) {
            let n = w.chars().count();
            let word = w.trim_end();
            if !word.is_empty() {
                run.push((word, pos, pos + word.chars().count()));
            }
            pos += n;
        }
        base += b.text.chars().count() + 2;
    }
    flush(&mut run, &run_key, run_md, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(text: &str, page: Option<u32>) -> Block {
        Block {
            text: text.into(),
            page,
            section: None,
            markdown: false,
            recognised: false,
        }
    }

    #[test]
    fn passages_never_cross_pages_and_keep_offsets() {
        let blocks = [b("alpha beta gamma", Some(1)), b("delta epsilon", Some(2))];
        let c = chunk(&blocks, ChunkOptions::default());
        assert_eq!(c.len(), 2);
        assert_eq!(
            (c[0].page, c[0].text.as_str()),
            (Some(1), "alpha beta gamma")
        );
        assert_eq!((c[0].char_start, c[0].char_end), (0, 16));
        assert_eq!(c[1].page, Some(2));
        assert_eq!(c[1].char_start, 18, "after the two-character separator");
    }

    #[test]
    fn markdown_passages_keep_their_line_breaks_and_offsets() {
        let table = "| Release | Theme |\n| --- | --- |\n| 0.3.8 | Make long audio safe |";
        let blocks = [
            Block {
                text: "Intro paragraph.".into(),
                page: None,
                section: None,
                markdown: true,
                recognised: false,
            },
            Block {
                text: table.into(),
                page: None,
                section: None,
                markdown: true,
                recognised: false,
            },
        ];
        let c = chunk(&blocks, ChunkOptions::default());
        assert_eq!(c.len(), 1);
        assert_eq!(
            c[0].text,
            format!("Intro paragraph.\n\n{table}"),
            "source kept as written"
        );
        assert_eq!(
            (c[0].char_start, c[0].char_end),
            (0, c[0].text.chars().count())
        );
    }

    #[test]
    fn long_runs_split_with_overlap() {
        let words: Vec<String> = (0..500).map(|i| format!("w{i}")).collect();
        let c = chunk(
            &[b(&words.join(" "), None)],
            ChunkOptions {
                target_words: 100,
                overlap_words: 10,
            },
        );
        assert!(c.len() >= 5);
        assert!(c[0].text.split(' ').count() == 100);
        let tail: Vec<_> = c[0].text.split(' ').skip(90).collect();
        let head: Vec<_> = c[1].text.split(' ').take(10).collect();
        assert_eq!(tail, head, "overlap repeats the last words");
        assert!(c.last().unwrap().text.ends_with("w499"));
    }

    #[test]
    fn same_page_blocks_merge_and_empty_input_is_empty() {
        let c = chunk(
            &[b("one two", Some(1)), b("three", Some(1))],
            ChunkOptions::default(),
        );
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].text, "one two three");
        assert!(chunk(&[], ChunkOptions::default()).is_empty());
    }
}
