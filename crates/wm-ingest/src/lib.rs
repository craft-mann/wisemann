//! Reading documents (M2): parsers per type, the chunker and the folder scanner. Pure and synchronous:
//! no database, no network. The daemon decides when to run it (and runs it off the async threads).
//!
//! Locations matter more than anything here: every passage keeps the page (or slide, or sheet name)
//! it came from, because the answer's citation must open at the right place (FR-COL-03, FR-ASK-03).

mod chunk;
mod parse;
mod scan;

pub use chunk::{chunk, Chunk, ChunkOptions};
pub use parse::{parse, Block, Parsed};
pub use scan::{hash_file, is_junk, scan, Found};

/// What we can read. Anything else is listed as "not supported" (FR-COL-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Docx,
    Xlsx,
    Pptx,
    Markdown,
    Text,
    Html,
    Eml,
    Rtf,
    Odt,
    Csv,
    Epub,
    /// PNG, JPEG, HEIC or TIFF: read by text recognition (FR-COL-08).
    Image,
}

impl Kind {
    pub fn from_path(path: &std::path::Path) -> Option<Kind> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        Some(match ext.as_str() {
            "pdf" => Kind::Pdf,
            "docx" => Kind::Docx,
            "xlsx" => Kind::Xlsx,
            "pptx" => Kind::Pptx,
            "md" | "markdown" => Kind::Markdown,
            "txt" | "text" => Kind::Text,
            "html" | "htm" => Kind::Html,
            "eml" => Kind::Eml,
            "rtf" => Kind::Rtf,
            "odt" => Kind::Odt,
            "csv" | "tsv" => Kind::Csv,
            "epub" => Kind::Epub,
            "png" | "jpg" | "jpeg" | "heic" | "heif" | "tif" | "tiff" => Kind::Image,
            _ => return None,
        })
    }

    pub fn mime(self) -> &'static str {
        match self {
            Kind::Pdf => "application/pdf",
            Kind::Docx => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            Kind::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Kind::Pptx => {
                "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            }
            Kind::Markdown => "text/markdown",
            Kind::Text => "text/plain",
            Kind::Html => "text/html",
            Kind::Eml => "message/rfc822",
            Kind::Rtf => "application/rtf",
            Kind::Odt => "application/vnd.oasis.opendocument.text",
            Kind::Csv => "text/csv",
            Kind::Epub => "application/epub+zip",
            Kind::Image => "image/*",
        }
    }
}

/// Why a file could not be read. `code` is stored on the file and shown with a fix (FR-COL-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    pub code: &'static str,
    pub detail: String,
}

impl ReadError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        ReadError {
            code,
            detail: detail.into(),
        }
    }
}

pub const PDF_ENCRYPTED: &str = "PDF_ENCRYPTED";
pub const FILE_LOCKED: &str = "FILE_LOCKED";
pub const PARSE_FAILED: &str = "PARSE_FAILED";
pub const FILE_TOO_LARGE: &str = "FILE_TOO_LARGE";
/// Files over this size are skipped with a clear reason rather than exhausting memory.
pub const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;
