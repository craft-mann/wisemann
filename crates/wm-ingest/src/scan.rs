use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

/// A file found under a source: path, size and modification time (unix seconds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub size: u64,
    pub mtime: i64,
}

/// Files that are never documents: Office lock and temp files (`~$report.docx`, `~WRD0001.tmp`), editor
/// backups (`notes.txt~`), partial downloads, and system files Windows leaves behind. They are skipped
/// everywhere (first scan, watcher, re-index), so they never show up as files or as "couldn't be read".
pub fn is_junk(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("~$")
        || n.ends_with('~')
        || [
            ".tmp",
            ".temp",
            ".part",
            ".partial",
            ".crdownload",
            ".download",
        ]
        .iter()
        .any(|e| n.ends_with(e))
        || matches!(n.as_str(), "thumbs.db" | "ehthumbs.db" | "desktop.ini")
}

/// List the regular files under `root` (the root itself when it is a file). Hidden files and folders
/// (a leading dot), symlinks and junk files ([`is_junk`]) are skipped: symlinks could lead outside what
/// the user chose.
pub fn scan(root: &Path, recursive: bool) -> Vec<Found> {
    let mut walk = walkdir::WalkDir::new(root).follow_links(false);
    if !recursive {
        walk = walk.max_depth(1);
    }
    walk.into_iter()
        .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && !is_junk(&e.file_name().to_string_lossy()))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let mtime = m
                .modified()
                .ok()?
                .duration_since(UNIX_EPOCH)
                .ok()?
                .as_secs() as i64;
            Some(Found {
                path: e.into_path(),
                size: m.len(),
                mtime,
            })
        })
        .collect()
}

/// SHA-256 of the file, streamed.
pub fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn office_lock_files_and_other_junk_are_recognised() {
        for junk in [
            "~$ce Ngo - Senior AI Engineer.docx",
            "~$inh Phan - Senior.docx",
            "~WRD0001.tmp",
            "notes.txt~",
            "movie.mp4.crdownload",
            "report.pdf.part",
            "Thumbs.db",
            "desktop.ini",
        ] {
            assert!(is_junk(junk), "{junk}");
        }
        for real in [
            "Eric Truong - Senior AI Engineer.docx",
            "handbook.pdf",
            "budget~2027.xlsx",
            "tmp-plan.md",
        ] {
            assert!(!is_junk(real), "{real}");
        }
    }

    #[test]
    fn scan_skips_junk_but_keeps_real_files() {
        let d = std::env::temp_dir().join(format!("wm-scan-junk-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for f in ["real.docx", "~$real.docx", "~WRL0002.tmp"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let names: Vec<String> = scan(&d, true)
            .into_iter()
            .map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        std::fs::remove_dir_all(&d).ok();
        assert_eq!(names, vec!["real.docx"]);
    }
}
