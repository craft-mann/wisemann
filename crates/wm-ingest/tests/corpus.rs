//! FR-COL-03: each type in the fixture corpus yields text and the right locations.

use std::path::PathBuf;
use wm_ingest::{chunk, parse, scan, ChunkOptions, Kind};

fn docs() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/docs")
}
fn read(name: &str) -> wm_ingest::Parsed {
    let p = docs().join(name);
    parse(&p, Kind::from_path(&p).expect("supported")).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}
fn has(p: &wm_ingest::Parsed, needle: &str, page: Option<u32>, section: Option<&str>) {
    assert!(
        p.blocks.iter().any(|b| b.text.contains(needle)
            && (page.is_none() || b.page == page)
            && (section.is_none() || b.section.as_deref() == section)),
        "no block with {needle:?} page={page:?} section={section:?} in {:#?}",
        p.blocks
    );
}

#[test]
fn pdf_pages() {
    let p = read("handbook.pdf");
    assert_eq!(p.pages, Some(2));
    has(&p, "annual leave", Some(1), None);
    has(&p, "manager approval", Some(2), None);
}

#[test]
fn scanned_pdf_has_no_text() {
    let p = read("scan.pdf");
    assert!(p.is_empty());
    assert_eq!((p.pages, p.pages_without_text), (Some(2), 2));
}

#[test]
fn docx_headings_become_sections() {
    let p = read("contract.docx");
    has(&p, "thirty days", None, Some("Termination"));
    has(&p, "twelve months", None, Some("Liability"));
}

#[test]
fn pptx_slides_are_pages_in_numeric_order() {
    let p = read("roadmap.pptx");
    assert_eq!(p.pages, Some(3));
    has(&p, "Vision", Some(1), None);
    has(&p, "September", Some(2), None);
    has(&p, "risks", Some(10), None);
    let pages: Vec<_> = p.blocks.iter().filter_map(|b| b.page).collect();
    assert_eq!(pages, [1, 2, 10], "slide10 sorts after slide2");
}

#[test]
fn xlsx_sheet_name_is_the_section() {
    let p = read("budget.xlsx");
    has(&p, "Hosting\t1200", None, Some("Q3 Budget"));
}

#[test]
fn markdown_html_text_eml() {
    has(
        &read("notes.md"),
        "password manager",
        None,
        Some("Security"),
    );
    has(&read("notes.md"), "laptop", None, Some("Onboarding"));
    has(&read("policy.html"), "receipts", None, Some("Expenses"));
    has(&read("readme.txt"), "reception", None, None);
    has(
        &read("kickoff.eml"),
        "Monday",
        None,
        Some("Project kickoff"),
    );
}

#[test]
fn rtf_odt_csv_epub() {
    let rtf = read("memo.rtf");
    has(&rtf, "Bicycles are kept in the yard.", None, None);
    has(&rtf, "Café opens at nine.", None, None);
    has(&rtf, "Người dùng phải ký tên.", None, None);
    assert!(
        !rtf.blocks
            .iter()
            .any(|b| b.text.contains("Hidden") || b.text.contains("Arial")),
        "font table and document info are not text: {:#?}",
        rtf.blocks
    );
    let odt = read("minutes.odt");
    has(
        &odt,
        "approved the annual budget",
        None,
        Some("Board minutes"),
    );
    has(&odt, "Finance files the report", None, Some("Actions"));
    let csv = read("staff.csv");
    has(
        &csv,
        "An\tEngineer\tWorks on search, indexing",
        None,
        Some("staff"),
    );
    has(&csv, "Says \"hello\"", None, Some("staff"));
    let epub = read("guide.epub");
    has(&epub, "Install the tool", None, Some("Getting started"));
    has(&epub, "Restart the service", None, Some("Troubleshooting"));
    assert!(
        epub.blocks[0].text.contains("Install"),
        "chapters follow the spine, not the manifest"
    );
}

#[test]
fn unsupported_types_are_not_read_and_scan_lists_everything_visible() {
    assert!(Kind::from_path(&docs().join("drawing.gif")).is_none());
    assert_eq!(
        Kind::from_path(&docs().join("broken.png")),
        Some(Kind::Image)
    );
    let found = scan(&docs(), true);
    assert!(found.len() >= 15);
    assert!(found.iter().all(|f| f.size > 0));
}

#[test]
fn chunks_keep_the_page() {
    let p = read("handbook.pdf");
    let c = chunk(&p.blocks, ChunkOptions::default());
    assert!(c
        .iter()
        .any(|c| c.page == Some(2) && c.text.contains("Remote")));
}

#[test]
fn broken_files_report_a_code_not_a_panic() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("bad.docx");
    std::fs::write(&f, b"not a zip").unwrap();
    let e = parse(&f, Kind::Docx).unwrap_err();
    assert_eq!(e.code, wm_ingest::PARSE_FAILED);
    let g = d.path().join("bad.pdf");
    std::fs::write(&g, b"%PDF-1.4 garbage").unwrap();
    assert!(parse(&g, Kind::Pdf).is_err());
}
