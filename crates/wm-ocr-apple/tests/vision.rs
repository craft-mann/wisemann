//! Vision on the fixture scans (FR-COL-08). Skipped off macOS.
use std::path::PathBuf;
use wm_ocr_apple::{available, recognise_image, recognise_pdf_page, OcrError};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/scans")
        .join(name)
}

fn joined(p: Vec<String>) -> String {
    p.join(" ").to_lowercase()
}

#[test]
fn reads_an_english_photo() {
    if !available() {
        return;
    }
    let t = joined(recognise_image(&fixture("photo-en.jpg")).unwrap());
    assert!(t.contains("two tablets in 24 hours"), "{t}");
    assert!(t.contains("headache, dry mouth or tiredness"), "{t}");
}

#[test]
fn reads_a_vietnamese_photo_with_its_tone_marks() {
    if !available() {
        return;
    }
    let t = joined(recognise_image(&fixture("photo-vi.jpg")).unwrap());
    assert!(t.contains("hai viên trong 24 giờ"), "{t}");
    assert!(t.contains("đau đầu, khô miệng"), "{t}");
}

#[test]
fn reads_a_scanned_pdf_page_and_reports_a_missing_page() {
    if !available() {
        return;
    }
    let pdf = fixture("scan-vi.pdf");
    let t = joined(recognise_pdf_page(&pdf, 1).unwrap());
    assert!(
        t.contains("24 tháng") && t.contains("18.500.000 đồng"),
        "{t}"
    );
    assert_eq!(recognise_pdf_page(&pdf, 2), Err(OcrError::NoSuchPage));
    assert_eq!(recognise_pdf_page(&pdf, 0), Err(OcrError::NoSuchPage));
}

/// A PDF whose page is small (a cropped or low-resolution scan) must be drawn at the full page size, not at one
/// pixel per point in the middle of a blank bitmap (the drawing transform never enlarges a page).
#[test]
fn a_small_scanned_page_is_drawn_at_full_size() {
    if !available() {
        return;
    }
    let pdf =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../eval/scans-corpus/en-warranty.pdf");
    let t = joined(recognise_pdf_page(&pdf, 1).unwrap());
    assert!(
        t.contains("covered for 24 months from the date of purchase"),
        "{t}"
    );
}
