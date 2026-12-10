//! Text recognition through Apple's Vision framework (FR-COL-08). A page of a scanned PDF, or an image file
//! (PNG, JPEG, HEIC, TIFF), goes in; paragraphs of text come out. Everything runs on the device: no model is
//! downloaded and no network is used.
//!
//! This is the one crate in the workspace allowed to use `unsafe` (see `Cargo.toml`): the unsafe code is the
//! calls into `src/vision.m` below. On other platforms every call returns [`OcrError::Unavailable`], so the
//! rest of the workspace builds and tests there.

use std::path::Path;

/// Why a page or image could not be read. The caller marks the file `needs_ocr` and moves on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrError {
    /// Not macOS, so there is no Vision.
    Unavailable,
    /// The file could not be opened, is not an image or PDF, or is locked.
    Unreadable,
    /// The PDF has no such page.
    NoSuchPage,
    /// Vision itself failed on this image.
    Failed,
}

impl std::fmt::Display for OcrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            OcrError::Unavailable => "text recognition is not available on this system",
            OcrError::Unreadable => "the file could not be opened for recognition",
            OcrError::NoSuchPage => "no such page",
            OcrError::Failed => "recognition failed",
        })
    }
}

impl std::error::Error for OcrError {}

/// True where recognition can run (macOS).
pub fn available() -> bool {
    cfg!(target_os = "macos")
}

/// Recognise the text of an image file. Paragraphs, each with its lines joined by a space.
pub fn recognise_image(path: &Path) -> Result<Vec<String>, OcrError> {
    imp::image(path)
}

/// Recognise the text of one PDF page (1-based), drawn at about 200 dpi.
pub fn recognise_pdf_page(path: &Path, page: u32) -> Result<Vec<String>, OcrError> {
    imp::pdf_page(path, page)
}

/// Split the recogniser's output into paragraphs: a blank line separates them, a single line break is only
/// where the line wrapped.
fn paragraphs(raw: &str) -> Vec<String> {
    raw.split("\n\n")
        .map(|p| {
            p.split_whitespace()
                .filter(|w| !mixes_scripts(w))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|p| !p.is_empty())
        .collect()
}

/// A word with both Latin and Cyrillic or Thai letters. Real text does not do this; Vision does when it reads a
/// stamp or a signature lying over print. Nothing else is dropped: its confidence score does not tell junk from
/// damaged real text.
fn mixes_scripts(word: &str) -> bool {
    let latin = word
        .chars()
        .any(|c| c.is_alphabetic() && (c < '\u{250}' || ('\u{1E00}'..='\u{1EFF}').contains(&c)));
    let other = word
        .chars()
        .any(|c| matches!(c, '\u{400}'..='\u{52F}' | '\u{E01}'..='\u{E5B}'));
    latin && other
}

#[cfg(target_os = "macos")]
mod imp {
    use super::{paragraphs, OcrError};
    use std::ffi::{c_char, c_int, c_uint, CStr, CString};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    extern "C" {
        fn wm_ocr_image(path: *const c_char, out: *mut *mut c_char) -> c_int;
        fn wm_ocr_pdf_page(path: *const c_char, page: c_uint, out: *mut *mut c_char) -> c_int;
        fn wm_ocr_free(s: *mut c_char);
    }

    /// Run one of the C calls and turn its result into paragraphs.
    fn call(
        path: &Path,
        run: impl FnOnce(*const c_char, *mut *mut c_char) -> c_int,
    ) -> Result<Vec<String>, OcrError> {
        let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| OcrError::Unreadable)?;
        let mut out: *mut c_char = std::ptr::null_mut();
        let rc = run(c.as_ptr(), &mut out);
        // SAFETY: on success the C side set `out` to a NUL-terminated string it allocated with malloc; we copy
        // it and give it back to `wm_ocr_free` exactly once. On failure it is null and never read.
        let text = (rc == 0 && !out.is_null()).then(|| unsafe {
            let s = CStr::from_ptr(out).to_string_lossy().into_owned();
            wm_ocr_free(out);
            s
        });
        match (rc, text) {
            (0, Some(t)) => Ok(paragraphs(&t)),
            (1, _) => Err(OcrError::Unreadable),
            (2, _) => Err(OcrError::NoSuchPage),
            _ => Err(OcrError::Failed),
        }
    }

    pub fn image(path: &Path) -> Result<Vec<String>, OcrError> {
        // SAFETY: `p` is a valid NUL-terminated path and `o` a valid out pointer for the whole call.
        call(path, |p, o| unsafe { wm_ocr_image(p, o) })
    }

    pub fn pdf_page(path: &Path, page: u32) -> Result<Vec<String>, OcrError> {
        // SAFETY: as above.
        call(path, |p, o| unsafe { wm_ocr_pdf_page(p, page, o) })
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::OcrError;
    use std::path::Path;

    pub fn image(_: &Path) -> Result<Vec<String>, OcrError> {
        Err(OcrError::Unavailable)
    }

    pub fn pdf_page(_: &Path, _: u32) -> Result<Vec<String>, OcrError> {
        Err(OcrError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stamp_junk_that_mixes_scripts_is_dropped_and_other_text_is_kept() {
        // "N\u{443}H\u{430}" is Latin with two Cyrillic letters; the Russian word alone is real text.
        let raw = "Địa chỉ: Số 12\n\u{110}N N\u{443}H\u{430} An Bình\n\nD\u{e1a}\n\nМосква 2026";
        assert_eq!(
            super::paragraphs(raw),
            ["Địa chỉ: Số 12 \u{110}N An Bình", "Москва 2026"]
        );
    }

    use super::*;

    #[test]
    fn line_breaks_inside_a_paragraph_become_spaces() {
        assert_eq!(
            paragraphs("one two\nthree\n\nfour\n\n\n  \nfive "),
            vec!["one two three", "four", "five"]
        );
        assert!(paragraphs("").is_empty());
    }

    #[test]
    fn a_missing_or_foreign_file_is_a_clean_error_never_a_crash() {
        if !available() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            recognise_image(&d.path().join("nope.png")),
            Err(OcrError::Unreadable)
        );
        let junk = d.path().join("junk.png");
        std::fs::write(&junk, b"not an image").unwrap();
        assert_eq!(recognise_image(&junk), Err(OcrError::Unreadable));
        assert_eq!(recognise_pdf_page(&junk, 1), Err(OcrError::Unreadable));
    }
}
