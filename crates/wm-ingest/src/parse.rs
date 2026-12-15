use std::io::Read;
use std::path::Path;

use crate::{
    Kind, ReadError, FILE_LOCKED, FILE_TOO_LARGE, MAX_FILE_BYTES, PARSE_FAILED, PDF_ENCRYPTED,
};

/// One run of text with where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub text: String,
    /// Page (PDF) or slide number (PPTX); `None` where the format has no pages.
    pub page: Option<u32>,
    /// Nearest heading, sheet name or e-mail subject.
    pub section: Option<String>,
    /// `text` is Markdown source (tables, lists, code): the chunker keeps its line breaks so the reader can
    /// render it and the highlighted sentence lines up with the rendered text.
    pub markdown: bool,
    /// The text came from text recognition, not from the file itself (FR-COL-08).
    pub recognised: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    pub blocks: Vec<Block>,
    pub pages: Option<u32>,
    /// PDF pages that held no text (scans). All pages empty means the file needs OCR.
    pub pages_without_text: u32,
    /// Which pages those are (1-based); for an image file, page 1. The daemon recognises these (FR-COL-08).
    pub scan_pages: Vec<u32>,
}

impl Parsed {
    pub fn is_empty(&self) -> bool {
        self.blocks.iter().all(|b| b.text.trim().is_empty())
    }
}

fn blk(text: impl Into<String>, page: Option<u32>, section: Option<String>) -> Block {
    Block {
        text: text.into(),
        page,
        section,
        markdown: false,
        recognised: false,
    }
}

fn io_err(e: std::io::Error) -> ReadError {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => ReadError::new(FILE_LOCKED, e.to_string()),
        _ => ReadError::new(PARSE_FAILED, e.to_string()),
    }
}

fn bad(e: impl std::fmt::Display) -> ReadError {
    ReadError::new(PARSE_FAILED, e.to_string())
}

pub fn parse(path: &Path, kind: Kind) -> Result<Parsed, ReadError> {
    let meta = std::fs::metadata(path).map_err(io_err)?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(ReadError::new(
            FILE_TOO_LARGE,
            format!("{} bytes", meta.len()),
        ));
    }
    match kind {
        Kind::Text => text(path),
        Kind::Markdown => markdown(path),
        Kind::Html => html(path),
        Kind::Eml => eml(path),
        Kind::Rtf => rtf(path),
        Kind::Odt => odt(path),
        Kind::Csv => csv(path),
        Kind::Epub => epub(path),
        Kind::Docx => docx(path),
        Kind::Pptx => pptx(path),
        Kind::Xlsx => xlsx(path),
        Kind::Pdf => pdf(path),
        // The pixels are read by text recognition, not here: the file is one page with no text yet.
        Kind::Image => image(path),
    }
}

fn read_text(path: &Path) -> Result<String, ReadError> {
    let bytes = std::fs::read(path).map_err(io_err)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn paragraphs(s: &str) -> impl Iterator<Item = &str> {
    s.split("\n\n").map(str::trim).filter(|p| !p.is_empty())
}

fn text(path: &Path) -> Result<Parsed, ReadError> {
    let s = read_text(path)?;
    Ok(Parsed {
        blocks: paragraphs(&s).map(|p| blk(p, None, None)).collect(),
        ..Parsed::default()
    })
}

fn markdown(path: &Path) -> Result<Parsed, ReadError> {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
    let s = read_text(path)?;
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut blocks: Vec<Block> = vec![];
    let mut section: Option<String> = None;
    let mut depth = 0usize;
    let mut heading = String::new();
    let mut in_heading = false;
    // Each top-level block (paragraph, list, table, code block, quote...) becomes one block holding its own
    // Markdown source; headings only set the section.
    for (ev, range) in Parser::new_ext(&s, opts).into_offset_iter() {
        match ev {
            Event::Start(tag) => {
                if depth == 0 {
                    in_heading = matches!(tag, Tag::Heading { .. });
                    heading.clear();
                    if !in_heading {
                        let raw = s[range].trim();
                        if !raw.is_empty() {
                            blocks.push(Block {
                                text: raw.to_owned(),
                                page: None,
                                section: section.clone(),
                                markdown: true,
                                recognised: false,
                            });
                        }
                    }
                }
                depth += 1;
            }
            Event::End(TagEnd::Heading(_)) if depth == 1 => {
                depth = 0;
                in_heading = false;
                section = Some(heading.trim().to_owned()).filter(|h| !h.is_empty());
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::Text(t) | Event::Code(t) if in_heading => heading.push_str(&t),
            _ => {}
        }
    }
    Ok(Parsed {
        blocks,
        ..Parsed::default()
    })
}

fn html(path: &Path) -> Result<Parsed, ReadError> {
    let s = read_text(path)?;
    Ok(Parsed {
        blocks: html_blocks(&s)?,
        ..Parsed::default()
    })
}

/// The readable blocks of an HTML or XHTML document; a heading becomes the section of what follows.
fn html_blocks(s: &str) -> Result<Vec<Block>, ReadError> {
    use scraper::{Html, Selector};
    let doc = Html::parse_document(s);
    let sel = Selector::parse("h1,h2,h3,h4,h5,h6,p,li,pre,td,th,blockquote").map_err(bad)?;
    let (mut blocks, mut section) = (vec![], None);
    for el in doc.select(&sel) {
        let t: String = el.text().collect::<Vec<_>>().join(" ");
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            continue;
        }
        if el.value().name().starts_with('h') && el.value().name().len() == 2 {
            section = Some(t);
        } else {
            blocks.push(blk(t, None, section.clone()));
        }
    }
    Ok(blocks)
}

fn eml(path: &Path) -> Result<Parsed, ReadError> {
    let bytes = std::fs::read(path).map_err(io_err)?;
    let msg = mail_parser::MessageParser::default()
        .parse(&bytes)
        .ok_or_else(|| ReadError::new(PARSE_FAILED, "not a readable e-mail"))?;
    let subject = msg.subject().map(str::to_owned);
    let mut blocks = vec![];
    let mut i = 0;
    while let Some(body) = msg.body_text(i) {
        for p in paragraphs(&body) {
            blocks.push(blk(p, None, subject.clone()));
        }
        i += 1;
    }
    Ok(Parsed {
        blocks,
        ..Parsed::default()
    })
}

fn zip_entry(path: &Path, name: &str) -> Result<String, ReadError> {
    let f = std::fs::File::open(path).map_err(io_err)?;
    let mut z = zip::ZipArchive::new(f).map_err(bad)?;
    let mut e = z.by_name(name).map_err(bad)?;
    let mut s = String::new();
    e.read_to_string(&mut s).map_err(bad)?;
    Ok(s)
}

/// `&amp;`, `&#233;` and friends arrive as separate events in newer quick-xml.
fn push_ref(out: &mut String, r: &quick_xml::events::BytesRef<'_>) {
    if let Ok(Some(c)) = r.resolve_char_ref() {
        out.push(c);
        return;
    }
    match &*r.xml10_content() {
        "amp" => out.push('&'),
        "lt" => out.push('<'),
        "gt" => out.push('>'),
        "quot" => out.push('"'),
        "apos" => out.push('\''),
        _ => {}
    }
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn docx(path: &Path) -> Result<Parsed, ReadError> {
    use quick_xml::events::Event;
    let xml = zip_entry(path, "word/document.xml")?;
    let mut r = quick_xml::Reader::from_str(&xml);
    let (mut blocks, mut section) = (vec![], None::<String>);
    let (mut cur, mut in_t, mut heading) = (String::new(), false, false);
    loop {
        match r.read_event().map_err(bad)? {
            Event::Start(e) => match local(e.name().as_ref()) {
                "t" => in_t = true,
                "p" => {
                    cur.clear();
                    heading = false;
                }
                _ => {}
            },
            Event::Empty(e) => {
                if local(e.name().as_ref()) == "pStyle" {
                    heading = e
                        .attributes()
                        .flatten()
                        .any(|a| a.value.starts_with("Heading") || a.value.as_ref() == "Title");
                } else if matches!(local(e.name().as_ref()), "br" | "tab") {
                    cur.push(' ');
                }
            }
            Event::Text(t) if in_t => cur.push_str(&t.xml10_content()),
            Event::GeneralRef(r) if in_t => push_ref(&mut cur, &r),
            Event::End(e) => match local(e.name().as_ref()) {
                "t" => in_t = false,
                "p" => {
                    let t = cur.trim().to_owned();
                    if !t.is_empty() {
                        if heading {
                            section = Some(t);
                        } else {
                            blocks.push(blk(t, None, section.clone()));
                        }
                    }
                    cur.clear();
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(Parsed {
        blocks,
        ..Parsed::default()
    })
}

fn pptx(path: &Path) -> Result<Parsed, ReadError> {
    use quick_xml::events::Event;
    let f = std::fs::File::open(path).map_err(io_err)?;
    let mut z = zip::ZipArchive::new(f).map_err(bad)?;
    let mut slides: Vec<(u32, String)> = z
        .file_names()
        .filter_map(|n| {
            let n = n.ok()?;
            let num = n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?;
            Some((num.parse().ok()?, n.to_string()))
        })
        .collect();
    slides.sort();
    let mut blocks = vec![];
    for (n, name) in &slides {
        let mut xml = String::new();
        z.by_name(name)
            .map_err(bad)?
            .read_to_string(&mut xml)
            .map_err(bad)?;
        let mut r = quick_xml::Reader::from_str(&xml);
        let (mut cur, mut in_t) = (String::new(), false);
        loop {
            match r.read_event().map_err(bad)? {
                Event::Start(e) if local(e.name().as_ref()) == "t" => in_t = true,
                Event::Text(t) if in_t => cur.push_str(&t.xml10_content()),
                Event::GeneralRef(r) if in_t => push_ref(&mut cur, &r),
                Event::End(e) => match local(e.name().as_ref()) {
                    "t" => in_t = false,
                    "p" => {
                        let t = cur.trim().to_owned();
                        if !t.is_empty() {
                            blocks.push(blk(t, Some(*n), None));
                        }
                        cur.clear();
                    }
                    _ => {}
                },
                Event::Eof => break,
                _ => {}
            }
        }
    }
    Ok(Parsed {
        blocks,
        pages: Some(slides.len() as u32),
        ..Parsed::default()
    })
}

fn xlsx(path: &Path) -> Result<Parsed, ReadError> {
    use calamine::{open_workbook_auto, Reader};
    let mut wb = open_workbook_auto(path).map_err(bad)?;
    let mut blocks = vec![];
    for name in wb.sheet_names() {
        let range = wb.worksheet_range(&name).map_err(bad)?;
        for row in range.rows() {
            let line = row
                .iter()
                .map(|c| c.to_string())
                .filter(|c| !c.is_empty())
                .collect::<Vec<_>>()
                .join("\t");
            if !line.trim().is_empty() {
                blocks.push(blk(line, None, Some(name.clone())));
            }
        }
    }
    Ok(Parsed {
        blocks,
        ..Parsed::default()
    })
}

/// Rich Text Format: the body text, paragraph by paragraph. Font, colour and style tables, headers,
/// footers, pictures and every `\*` destination are skipped. `\'hh` bytes are read as Windows-1252 and
/// `\uN` as that Unicode character (Word writes Vietnamese with `\u`, so it reads right).
fn rtf(path: &Path) -> Result<Parsed, ReadError> {
    let bytes = std::fs::read(path).map_err(io_err)?;
    let s: String = bytes.iter().map(|&b| b as char).collect();
    if !s.trim_start().starts_with("{\\rtf") {
        return Err(ReadError::new(PARSE_FAILED, "not an RTF file"));
    }
    Ok(Parsed {
        blocks: rtf_text(&s)
            .split('\n')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| blk(p, None, None))
            .collect(),
        ..Parsed::default()
    })
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => HIGH[(b - 0x80) as usize],
        _ => b as char,
    }
}

fn rtf_text(s: &str) -> String {
    const SKIP: [&str; 14] = [
        "fonttbl",
        "colortbl",
        "stylesheet",
        "info",
        "pict",
        "header",
        "footer",
        "headerl",
        "headerr",
        "footerl",
        "footerr",
        "object",
        "themedata",
        "datastore",
    ];
    let c: Vec<char> = s.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    // One entry per open group: whether its text is skipped, and the `\uc` count to restore.
    let mut stack: Vec<(bool, usize)> = vec![];
    let (mut skip, mut uc, mut to_skip, mut star) = (false, 1usize, 0usize, false);
    while i < c.len() {
        let ch = c[i];
        if to_skip > 0 && !matches!(ch, '\\' | '{' | '}') {
            to_skip -= 1;
            i += 1;
            continue;
        }
        match ch {
            '{' => {
                stack.push((skip, uc));
                star = false;
                i += 1;
            }
            '}' => {
                if let Some((sk, u)) = stack.pop() {
                    skip = sk;
                    uc = u;
                }
                i += 1;
            }
            '\\' => {
                i += 1;
                let Some(&n) = c.get(i) else { break };
                if n == '\'' {
                    let hex: String = c.iter().skip(i + 1).take(2).collect();
                    if to_skip > 0 {
                        to_skip -= 1;
                    } else if let (false, Ok(b)) = (skip, u8::from_str_radix(&hex, 16)) {
                        out.push(cp1252(b));
                    }
                    i += 3;
                } else if n.is_ascii_alphabetic() {
                    let st = i;
                    while i < c.len() && c[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word: String = c[st..i].iter().collect();
                    let ns = i;
                    if i < c.len() && c[i] == '-' {
                        i += 1;
                    }
                    while i < c.len() && c[i].is_ascii_digit() {
                        i += 1;
                    }
                    let num: Option<i32> = c[ns..i].iter().collect::<String>().parse().ok();
                    if i < c.len() && c[i] == ' ' {
                        i += 1;
                    }
                    if star || SKIP.contains(&word.as_str()) {
                        skip = true;
                    }
                    star = false;
                    if skip {
                        continue;
                    }
                    match word.as_str() {
                        "par" | "sect" | "page" | "row" => out.push('\n'),
                        "line" | "tab" | "cell" => out.push(' '),
                        "emdash" => out.push('—'),
                        "endash" => out.push('–'),
                        "bullet" => out.push('•'),
                        "lquote" => out.push('‘'),
                        "rquote" => out.push('’'),
                        "ldblquote" => out.push('“'),
                        "rdblquote" => out.push('”'),
                        "uc" => uc = num.unwrap_or(1).max(0) as usize,
                        "u" => {
                            if let Some(v) = num {
                                let code = if v < 0 { v + 65536 } else { v } as u32;
                                out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                                to_skip = uc;
                            }
                        }
                        _ => {}
                    }
                } else {
                    // A control symbol: `\*` marks an optional destination; `\\`, `\{`, `\}` are characters.
                    i += 1;
                    match n {
                        '*' => star = true,
                        '\\' | '{' | '}' if !skip => out.push(n),
                        '~' if !skip => out.push(' '),
                        '_' if !skip => out.push('-'),
                        _ => {}
                    }
                }
            }
            '\r' | '\n' => i += 1,
            _ => {
                if !skip {
                    out.push(ch);
                }
                i += 1;
            }
        }
    }
    out
}

/// OpenDocument text: headings set the section; paragraphs and list items are blocks.
fn odt(path: &Path) -> Result<Parsed, ReadError> {
    use quick_xml::events::Event;
    let xml = zip_entry(path, "content.xml")?;
    let mut r = quick_xml::Reader::from_str(&xml);
    let (mut blocks, mut section) = (vec![], None::<String>);
    // Depth of the open `h` or `p`, so a span inside it is kept and the paragraph closes once.
    let (mut cur, mut open, mut heading) = (String::new(), 0usize, false);
    loop {
        match r.read_event().map_err(bad)? {
            Event::Start(e) => {
                let n = local(e.name().as_ref()).to_owned();
                if n == "h" || n == "p" {
                    if open == 0 {
                        cur.clear();
                        heading = n == "h";
                    }
                    open += 1;
                } else if open > 0 && matches!(n.as_str(), "s" | "tab" | "line-break") {
                    cur.push(' ');
                }
            }
            Event::Empty(e) if open > 0 => {
                if matches!(local(e.name().as_ref()), "s" | "tab" | "line-break") {
                    cur.push(' ');
                }
            }
            Event::Text(t) if open > 0 => cur.push_str(&t.xml10_content()),
            Event::GeneralRef(r) if open > 0 => push_ref(&mut cur, &r),
            Event::End(e) => {
                if matches!(local(e.name().as_ref()), "h" | "p") && open > 0 {
                    open -= 1;
                    if open == 0 {
                        let t = cur.split_whitespace().collect::<Vec<_>>().join(" ");
                        if !t.is_empty() {
                            if heading {
                                section = Some(t);
                            } else {
                                blocks.push(blk(t, None, section.clone()));
                            }
                        }
                        cur.clear();
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(Parsed {
        blocks,
        ..Parsed::default()
    })
}

/// Values separated by commas, semicolons or tabs: one block per row, cells joined by a tab (as a sheet is).
/// The file name is the section.
fn csv(path: &Path) -> Result<Parsed, ReadError> {
    let s = read_text(path)?;
    let s = s.trim_start_matches('\u{feff}');
    let first = s.lines().next().unwrap_or("");
    let delim = [',', ';', '\t']
        .into_iter()
        .max_by_key(|d| first.matches(*d).count())
        .filter(|d| first.contains(*d))
        .unwrap_or(',');
    let name = path.file_stem().and_then(|n| n.to_str()).map(str::to_owned);
    let mut blocks = vec![];
    let (mut row, mut cell, mut quoted) = (Vec::<String>::new(), String::new(), false);
    let mut chars = s.chars().peekable();
    let mut end_row = |row: &mut Vec<String>, cell: &mut String| {
        row.push(std::mem::take(cell).trim().to_owned());
        let line = std::mem::take(row)
            .into_iter()
            .filter(|c| !c.is_empty())
            .collect::<Vec<_>>()
            .join("\t");
        if !line.is_empty() {
            blocks.push(blk(line, None, name.clone()));
        }
    };
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == delim && !quoted => row.push(std::mem::take(&mut cell).trim().to_owned()),
            '\r' if !quoted => {}
            '\n' if !quoted => end_row(&mut row, &mut cell),
            '\n' | '\r' => cell.push(' '),
            c => cell.push(c),
        }
    }
    end_row(&mut row, &mut cell);
    Ok(Parsed {
        blocks,
        ..Parsed::default()
    })
}

/// EPUB: the chapters in reading order (the package's spine); headings set the section.
fn epub(path: &Path) -> Result<Parsed, ReadError> {
    use quick_xml::events::Event;
    let container = zip_entry(path, "META-INF/container.xml")?;
    let mut opf_path = None;
    let mut r = quick_xml::Reader::from_str(&container);
    loop {
        match r.read_event().map_err(bad)? {
            Event::Start(e) | Event::Empty(e) if local(e.name().as_ref()) == "rootfile" => {
                opf_path = e
                    .attributes()
                    .flatten()
                    .find(|a| a.key.as_ref() == "full-path")
                    .map(|a| a.value.to_string());
                break;
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let opf_path = opf_path.ok_or_else(|| ReadError::new(PARSE_FAILED, "no package file"))?;
    let opf = zip_entry(path, &opf_path)?;
    let base = opf_path
        .rsplit_once('/')
        .map(|(d, _)| format!("{d}/"))
        .unwrap_or_default();
    let (mut manifest, mut spine) = (std::collections::HashMap::new(), vec![]);
    let mut r = quick_xml::Reader::from_str(&opf);
    loop {
        match r.read_event().map_err(bad)? {
            Event::Start(e) | Event::Empty(e) => {
                let get = |k: &str| {
                    e.attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == k)
                        .map(|a| a.value.to_string())
                };
                match local(e.name().as_ref()) {
                    "item" => {
                        if let (Some(id), Some(href)) = (get("id"), get("href")) {
                            manifest.insert(id, href);
                        }
                    }
                    "itemref" => spine.extend(get("idref")),
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let mut blocks = vec![];
    for id in spine {
        let Some(href) = manifest.get(&id) else {
            continue;
        };
        let href = href.split('#').next().unwrap_or(href);
        let Ok(chapter) = zip_entry(path, &format!("{base}{href}")) else {
            continue;
        };
        blocks.extend(html_blocks(&chapter)?);
    }
    Ok(Parsed {
        blocks,
        ..Parsed::default()
    })
}

fn pdf(path: &Path) -> Result<Parsed, ReadError> {
    let doc = lopdf::Document::load(path).map_err(|e| {
        let s = e.to_string();
        if s.to_ascii_lowercase().contains("encrypt") || s.to_ascii_lowercase().contains("password")
        {
            ReadError::new(PDF_ENCRYPTED, s)
        } else {
            ReadError::new(PARSE_FAILED, s)
        }
    })?;
    if doc.is_encrypted() {
        return Err(ReadError::new(PDF_ENCRYPTED, "password protected"));
    }
    let pages = doc.get_pages();
    let mut blocks = vec![];
    let mut empty = vec![];
    for &n in pages.keys() {
        let t = doc.extract_text(&[n]).unwrap_or_default();
        let mut any = false;
        for p in paragraphs(&t.replace("\r\n", "\n")) {
            any = true;
            blocks.push(blk(p, Some(n), None));
        }
        if !any {
            empty.push(n);
        }
    }
    Ok(Parsed {
        blocks,
        pages: Some(pages.len() as u32),
        pages_without_text: empty.len() as u32,
        scan_pages: empty,
    })
}

fn image(path: &Path) -> Result<Parsed, ReadError> {
    // Opening it is the check that it is a readable file at all; whether it is a picture is for the recogniser.
    std::fs::File::open(path).map_err(io_err)?;
    Ok(Parsed {
        blocks: vec![],
        pages: Some(1),
        pages_without_text: 1,
        scan_pages: vec![1],
    })
}
