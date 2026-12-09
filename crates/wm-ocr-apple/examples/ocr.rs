//! `cargo run -p wm-ocr-apple --example ocr -- FILE [PAGE]`: print what Vision reads from an image or a PDF page.
use std::path::Path;

fn main() {
    let mut a = std::env::args().skip(1);
    let file = a.next().expect("usage: ocr FILE [PAGE]");
    let p = Path::new(&file);
    let r = if file.to_lowercase().ends_with(".pdf") {
        wm_ocr_apple::recognise_pdf_page(p, a.next().and_then(|n| n.parse().ok()).unwrap_or(1))
    } else {
        wm_ocr_apple::recognise_image(p)
    };
    match r {
        Ok(ps) => ps.iter().for_each(|p| println!("{p}\n")),
        Err(e) => eprintln!("error: {e}"),
    }
}
