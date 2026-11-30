//! Resumable, verified downloads (FR-MOD-03): HTTPS Range requests streamed to `<file>.part`, SHA-256
//! computed while streaming, renamed on a match, deleted on a mismatch.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use url::Url;
use wm_types::{AppError, ErrorCode};

use crate::net;

/// What to fetch and what it must hash to.
#[derive(Debug, Clone)]
pub struct Source {
    pub url: Url,
    pub sha256: String,
    pub size_bytes: u64,
}

/// Bytes on disk so far, out of the total.
#[derive(Debug, Clone, Copy)]
pub struct Progress {
    pub downloaded: u64,
    pub total: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DownloadOutcome {
    Done(PathBuf),
    /// Stopped on request; the `.part` file is kept so the next call resumes.
    Paused,
}

/// Safety margin kept free after a download (spec 02, "Recommendation rule").
const DISK_MARGIN: u64 = 2_000_000_000;

fn err(code: ErrorCode, detail: impl Into<String>) -> AppError {
    AppError::new(code, detail)
}
fn io(e: std::io::Error) -> AppError {
    match e.raw_os_error() {
        Some(28) => err(ErrorCode::DiskFull, e.to_string()),
        _ => err(ErrorCode::Internal, e.to_string()),
    }
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

async fn hash_file(path: &Path) -> std::io::Result<(String, u64)> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let mut f = std::fs::File::open(path)?;
        let (mut h, mut n, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 20]);
        loop {
            let k = f.read(&mut buf)?;
            if k == 0 {
                break;
            }
            h.update(&buf[..k]);
            n += k as u64;
        }
        Ok((hex(h), n))
    })
    .await
    .map_err(std::io::Error::other)?
}

/// Where the file goes. `free_disk` (bytes free on that volume, if known) is checked before any byte is fetched.
#[derive(Debug, Clone, Copy)]
pub struct Dest<'a> {
    pub dir: &'a Path,
    pub file_name: &'a str,
    pub free_disk: Option<u64>,
}

/// Download `src` into `dir/file_name`. Safe to call again after a pause, a crash or a lost connection.
pub async fn download(
    client: &reqwest::Client,
    network_allowed: bool,
    src: &Source,
    dest: Dest<'_>,
    cancel: &AtomicBool,
    on_progress: impl Fn(Progress),
) -> Result<DownloadOutcome, AppError> {
    let Dest {
        dir,
        file_name,
        free_disk,
    } = dest;
    net::check(&src.url, network_allowed)?;
    tokio::fs::create_dir_all(dir).await.map_err(io)?;
    let final_path = dir.join(file_name);
    let part = dir.join(format!("{file_name}.part"));
    let total = src.size_bytes;

    // Already downloaded and still intact?
    if final_path.exists() {
        match hash_file(&final_path).await {
            Ok((h, _)) if h == src.sha256 => {
                on_progress(Progress {
                    downloaded: total,
                    total,
                });
                return Ok(DownloadOutcome::Done(final_path));
            }
            _ => tokio::fs::remove_file(&final_path).await.map_err(io)?,
        }
    }

    // Pick up a partial download: hash what is there, then continue after it.
    let mut have = 0u64;
    let mut hasher = Sha256::new();
    if part.exists() {
        let len = tokio::fs::metadata(&part).await.map_err(io)?.len();
        if len > total {
            tokio::fs::remove_file(&part).await.map_err(io)?;
        } else {
            let part2 = part.clone();
            let h = tokio::task::spawn_blocking(move || -> std::io::Result<Sha256> {
                use std::io::Read;
                let mut f = std::fs::File::open(part2)?;
                let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 20]);
                loop {
                    let k = f.read(&mut buf)?;
                    if k == 0 {
                        return Ok(h);
                    }
                    h.update(&buf[..k]);
                }
            })
            .await
            .map_err(|e| err(ErrorCode::Internal, e.to_string()))?
            .map_err(io)?;
            hasher = h;
            have = len;
        }
    }
    if let Some(free) = free_disk {
        if free < (total - have) + DISK_MARGIN {
            return Err(err(
                ErrorCode::DiskFull,
                format!("{} bytes free, {} needed", free, total - have + DISK_MARGIN),
            ));
        }
    }

    if have < total {
        let mut req = client.get(src.url.clone());
        if have > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
        }
        let resp = req
            .send()
            .await
            .map_err(|e| err(ErrorCode::EngineUnreachable, e.to_string()))?;
        let status = resp.status();
        let mut file = match status.as_u16() {
            206 => tokio::fs::OpenOptions::new()
                .append(true)
                .open(&part)
                .await
                .map_err(io)?,
            200 => {
                // The server ignored the Range header: start again from byte 0.
                have = 0;
                hasher = Sha256::new();
                tokio::fs::File::create(&part).await.map_err(io)?
            }
            s => return Err(err(ErrorCode::EngineUnreachable, format!("HTTP {s}"))),
        };
        on_progress(Progress {
            downloaded: have,
            total,
        });
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                file.flush().await.map_err(io)?;
                return Ok(DownloadOutcome::Paused);
            }
            let chunk = chunk.map_err(|e| err(ErrorCode::EngineUnreachable, e.to_string()))?;
            hasher.update(&chunk);
            file.write_all(&chunk).await.map_err(io)?;
            have += chunk.len() as u64;
            on_progress(Progress {
                downloaded: have,
                total,
            });
        }
        file.flush().await.map_err(io)?;
    }

    if have != total {
        // Connection ended early: keep the part for the next attempt.
        return Err(err(
            ErrorCode::EngineUnreachable,
            format!("got {have} of {total} bytes"),
        ));
    }
    if hex(hasher) != src.sha256 {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(err(ErrorCode::ModelChecksum, "SHA-256 does not match"));
    }
    tokio::fs::rename(&part, &final_path).await.map_err(io)?;
    Ok(DownloadOutcome::Done(final_path))
}
