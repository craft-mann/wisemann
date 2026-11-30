//! FR-MOD-03 against a throwaway local HTTP server: resume, checksum, corruption, allow-list.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;
use wm_models::{download, net, Dest, DownloadOutcome, Source};
use wm_types::ErrorCode;

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// Serves `body` with Range support. `cut` makes the first response stop after that many bytes
/// (a dropped connection). `ignore_range` answers 200 with the whole body every time.
async fn serve(body: Vec<u8>, cut: Option<usize>, ignore_range: bool) -> (Url, Arc<AtomicU64>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}/m.gguf", l.local_addr().unwrap())).unwrap();
    let hits = Arc::new(AtomicU64::new(0));
    let h2 = hits.clone();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let n = h2.fetch_add(1, Ordering::SeqCst);
            let body = body.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let k = s.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..k]).to_string();
                let start = req
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("range: bytes=")
                            .map(|r| r.trim_end_matches('-').parse::<usize>().unwrap())
                    })
                    .filter(|_| !ignore_range);
                let (status, from) = match start {
                    Some(f) => ("206 Partial Content", f),
                    None => ("200 OK", 0),
                };
                let part = &body[from..];
                let send = if n == 0 {
                    cut.map(|c| c.min(part.len())).unwrap_or(part.len())
                } else {
                    part.len()
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    part.len()
                );
                s.write_all(head.as_bytes()).await.unwrap();
                s.write_all(&part[..send]).await.unwrap();
                let _ = s.shutdown().await;
            });
        }
    });
    (url, hits)
}

fn body() -> Vec<u8> {
    (0..300_000u32).map(|i| (i % 251) as u8).collect()
}

fn src(url: &Url, b: &[u8]) -> Source {
    Source {
        url: url.clone(),
        sha256: sha(b),
        size_bytes: b.len() as u64,
    }
}

async fn run(
    url: &Url,
    b: &[u8],
    dir: &Path,
    cancel: &AtomicBool,
) -> Result<DownloadOutcome, wm_types::AppError> {
    download(
        &net::client(false),
        false,
        &src(url, b),
        Dest {
            dir,
            file_name: "m.gguf",
            free_disk: None,
        },
        cancel,
        |_| {},
    )
    .await
}

#[tokio::test]
async fn downloads_verifies_and_renames() {
    let (b, d) = (body(), tempfile::tempdir().unwrap());
    let (url, _) = serve(b.clone(), None, false).await;
    let out = run(&url, &b, d.path(), &AtomicBool::new(false))
        .await
        .unwrap();
    assert_eq!(out, DownloadOutcome::Done(d.path().join("m.gguf")));
    assert_eq!(std::fs::read(d.path().join("m.gguf")).unwrap(), b);
    assert!(!d.path().join("m.gguf.part").exists());
}

#[tokio::test]
async fn a_dropped_connection_resumes_from_the_part_file() {
    let (b, d) = (body(), tempfile::tempdir().unwrap());
    let (url, hits) = serve(b.clone(), Some(100_000), false).await;
    let first = run(&url, &b, d.path(), &AtomicBool::new(false))
        .await
        .unwrap_err();
    assert_eq!(first.code, ErrorCode::EngineUnreachable);
    let part = std::fs::metadata(d.path().join("m.gguf.part"))
        .unwrap()
        .len();
    assert!(
        part > 0 && part < b.len() as u64,
        "partial data kept: {part}"
    );
    run(&url, &b, d.path(), &AtomicBool::new(false))
        .await
        .unwrap();
    assert_eq!(std::fs::read(d.path().join("m.gguf")).unwrap(), b);
    assert_eq!(
        hits.load(Ordering::SeqCst),
        2,
        "second request used a Range"
    );
}

#[tokio::test]
async fn a_server_that_ignores_range_restarts_cleanly() {
    let (b, d) = (body(), tempfile::tempdir().unwrap());
    std::fs::write(d.path().join("m.gguf.part"), &b[..50_000]).unwrap();
    let (url, _) = serve(b.clone(), None, true).await;
    run(&url, &b, d.path(), &AtomicBool::new(false))
        .await
        .unwrap();
    assert_eq!(std::fs::read(d.path().join("m.gguf")).unwrap(), b);
}

#[tokio::test]
async fn a_corrupted_download_fails_verification_and_is_deleted() {
    let (b, d) = (body(), tempfile::tempdir().unwrap());
    let mut bad = b.clone();
    bad[1234] ^= 0xff;
    let (url, _) = serve(bad, None, false).await;
    let e = run(&url, &b, d.path(), &AtomicBool::new(false))
        .await
        .unwrap_err();
    assert_eq!(e.code, ErrorCode::ModelChecksum);
    assert!(!d.path().join("m.gguf").exists() && !d.path().join("m.gguf.part").exists());
}

#[tokio::test]
async fn pause_keeps_the_part_and_an_intact_file_is_not_fetched_again() {
    let (b, d) = (body(), tempfile::tempdir().unwrap());
    let (url, hits) = serve(b.clone(), None, false).await;
    let paused = run(&url, &b, d.path(), &AtomicBool::new(true))
        .await
        .unwrap();
    assert_eq!(paused, DownloadOutcome::Paused);
    run(&url, &b, d.path(), &AtomicBool::new(false))
        .await
        .unwrap();
    let before = hits.load(Ordering::SeqCst);
    run(&url, &b, d.path(), &AtomicBool::new(false))
        .await
        .unwrap();
    assert_eq!(
        hits.load(Ordering::SeqCst),
        before,
        "verified file: no request"
    );
}

#[tokio::test]
async fn disk_full_is_reported_before_any_download() {
    let (b, d) = (body(), tempfile::tempdir().unwrap());
    let (url, hits) = serve(b.clone(), None, false).await;
    let e = download(
        &net::client(false),
        false,
        &src(&url, &b),
        Dest {
            dir: d.path(),
            file_name: "m.gguf",
            free_disk: Some(1_000),
        },
        &AtomicBool::new(false),
        |_| {},
    )
    .await
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::DiskFull);
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn the_network_setting_blocks_hugging_face_but_not_loopback() {
    let d = tempfile::tempdir().unwrap();
    let hf = Source {
        url: Url::parse("https://huggingface.co/x/resolve/main/a.gguf").unwrap(),
        sha256: "0".repeat(64),
        size_bytes: 10,
    };
    let e = download(
        &net::client(false),
        false,
        &hf,
        Dest {
            dir: d.path(),
            file_name: "a.gguf",
            free_disk: None,
        },
        &AtomicBool::new(false),
        |_| {},
    )
    .await
    .unwrap_err();
    assert_eq!(e.code, ErrorCode::NetworkDisabled);
    assert!(
        !d.path().join("a.gguf.part").exists(),
        "nothing was written"
    );
}
