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

/// List the regular files under `root` (the root itself when it is a file). Hidden files and folders
/// (a leading dot) and symlinks are skipped: symlinks could lead outside what the user chose.
pub fn scan(root: &Path, recursive: bool) -> Vec<Found> {
    let mut walk = walkdir::WalkDir::new(root).follow_links(false);
    if !recursive {
        walk = walk.max_depth(1);
    }
    walk.into_iter()
        .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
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
