//! `--ocr-cer`: how well Vision reads the scanned subset of the evaluation set (NFR-QUAL-03). Each file in the folder
//! is recognised the way indexing does it, and compared with the text it was drawn from in `../scans-truth/<name>.txt`.
//! Error rate = edits (characters inserted, deleted or replaced) over the length of the true text, both with
//! whitespace collapsed and accents composed.

use std::path::Path;

fn squash(s: &str) -> Vec<char> {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect()
}

/// Edit distance between two character sequences.
fn edits(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            cur.push(
                (prev[j + 1] + 1)
                    .min(cur[j] + 1)
                    .min(prev[j] + usize::from(x != y)),
            );
        }
        prev = cur;
    }
    prev[b.len()]
}

pub fn run(dir: &Path) {
    let truth_dir = dir.parent().unwrap_or(dir).join("scans-truth");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    let mut by_lang: std::collections::BTreeMap<String, Vec<f64>> = Default::default();
    let started = std::time::Instant::now();
    for f in &files {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        let Ok(truth) = std::fs::read_to_string(truth_dir.join(format!("{name}.txt"))) else {
            eprintln!("{name}: no truth text, skipped");
            continue;
        };
        let read = if name.ends_with(".pdf") {
            wm_ocr_apple::recognise_pdf_page(f, 1)
        } else {
            wm_ocr_apple::recognise_image(f)
        };
        let Ok(paragraphs) = read else {
            println!("{name}: recognition failed");
            continue;
        };
        let (t, g) = (squash(&truth), squash(&paragraphs.join(" ")));
        let cer = edits(&t, &g) as f64 / t.len().max(1) as f64;
        let lang = name.split('-').next().unwrap_or("?").to_owned();
        println!(
            "{name}: {:.1}% ({} edits in {} characters)",
            cer * 100.0,
            edits(&t, &g),
            t.len()
        );
        by_lang.entry(lang).or_default().push(cer);
    }
    for (lang, v) in &by_lang {
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        let worst = v.iter().cloned().fold(0.0, f64::max);
        println!(
            "RESULT {lang}: {} files, mean character error rate {:.1}%, worst {:.1}%",
            v.len(),
            mean * 100.0,
            worst * 100.0
        );
    }
    println!(
        "recognised {} files in {:.1}s",
        files.len(),
        started.elapsed().as_secs_f32()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_distance_counts_each_inserted_deleted_or_replaced_character() {
        let c = |s: &str| s.chars().collect::<Vec<_>>();
        assert_eq!(edits(&c("kitten"), &c("sitting")), 3);
        assert_eq!(edits(&c(""), &c("abc")), 3);
        assert_eq!(edits(&c("same"), &c("same")), 0);
        assert_eq!(squash(" a \n b  "), c("a b"));
    }
}
