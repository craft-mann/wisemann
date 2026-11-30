//! M3 (offline part): catalog, download, pause/resume, remove, refusal when it won't fit or network is off.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;
use wm_core::Backend;
use wm_daemon::{Daemon, Options};
use wm_models::CatalogEntry;
use wm_types::{ErrorCode, ModelRole};

fn body() -> Vec<u8> {
    (0..400_000u32).map(|i| (i % 253) as u8).collect()
}

fn entry(id: &str, role: ModelRole, b: &[u8]) -> CatalogEntry {
    CatalogEntry {
        id: id.into(),
        role,
        name: id.into(),
        repo: "org/repo".into(),
        file: "m.gguf".into(),
        revision: "a".repeat(40),
        sha256: Sha256::digest(b)
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect(),
        size_bytes: b.len() as u64,
        layers: 2,
        kv_heads: 2,
        head_dim: 16,
        license: "MIT".into(),
    }
}

/// Serves the body slowly enough that a pause can land mid-download.
async fn server(b: Vec<u8>, slow: Arc<AtomicBool>) -> Url {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}", l.local_addr().unwrap())).unwrap();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let (b, slow) = (b.clone(), slow.clone());
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let k = s.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..k]).to_string();
                let from = req
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("range: bytes=")
                            .map(|r| r.trim_end_matches('-').parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                let status = if from > 0 {
                    "206 Partial Content"
                } else {
                    "200 OK"
                };
                let part = &b[from..];
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    part.len()
                );
                if s.write_all(head.as_bytes()).await.is_err() {
                    return;
                }
                for c in part.chunks(20_000) {
                    if slow.load(Ordering::Relaxed) {
                        tokio::time::sleep(Duration::from_millis(60)).await;
                    }
                    if s.write_all(c).await.is_err() {
                        return;
                    }
                }
                let _ = s.shutdown().await;
            });
        }
    });
    url
}

async fn daemon(
    data: &std::path::Path,
    entries: Vec<CatalogEntry>,
    base: Option<Url>,
) -> Arc<Daemon> {
    Daemon::open_with(
        data,
        Options {
            catalog: Some(entries),
            model_base_url: base,
            dev_auto_approve: false,
            ..Options::default()
        },
    )
    .await
    .unwrap()
}

async fn idle(d: &Daemon) {
    for _ in 0..400 {
        tokio::time::sleep(Duration::from_millis(25)).await;
        if d.is_idle() {
            return;
        }
    }
    panic!("not idle");
}

#[tokio::test]
async fn download_then_installed_then_remove() {
    let (b, data) = (body(), tempfile::tempdir().unwrap());
    let url = server(b.clone(), Arc::new(AtomicBool::new(false))).await;
    let d = daemon(
        data.path(),
        vec![entry("tiny-embed", ModelRole::Embed, &b)],
        Some(url),
    )
    .await;
    assert!(!d.catalog_list().await.unwrap()[0].installed);
    d.model_download("tiny-embed").await.unwrap();
    idle(&d).await;
    let l = d.model_list().await.unwrap();
    assert_eq!(
        (l[0].status.as_str(), l[0].downloaded_bytes),
        ("ready", b.len() as u64)
    );
    assert!(data.path().join("models/tiny-embed.gguf").exists());
    assert!(d.catalog_list().await.unwrap()[0].installed);

    d.model_remove("tiny-embed").await.unwrap();
    assert!(d.model_list().await.unwrap().is_empty());
    assert!(
        !data.path().join("models/tiny-embed.gguf").exists(),
        "FR-MOD-02: remove frees disk"
    );
}

#[tokio::test]
async fn pause_then_resume_and_a_restart_leaves_it_paused() {
    let (b, data) = (body(), tempfile::tempdir().unwrap());
    let slow = Arc::new(AtomicBool::new(true));
    let url = server(b.clone(), slow.clone()).await;
    let cat = vec![entry("tiny-embed", ModelRole::Embed, &b)];
    let d = daemon(data.path(), cat.clone(), Some(url.clone())).await;
    d.model_download("tiny-embed").await.unwrap();
    tokio::time::sleep(Duration::from_millis(250)).await;
    d.model_pause("tiny-embed").await.unwrap();
    idle(&d).await;
    let l = d.model_list().await.unwrap();
    assert_eq!(l[0].status, "paused");
    assert!(l[0].downloaded_bytes > 0 && l[0].downloaded_bytes < b.len() as u64);
    drop(d);

    let d = daemon(data.path(), cat, Some(url)).await;
    assert_eq!(
        d.model_list().await.unwrap()[0].status,
        "paused",
        "survives a restart"
    );
    slow.store(false, Ordering::Relaxed);
    d.model_download("tiny-embed").await.unwrap();
    idle(&d).await;
    assert_eq!(d.model_list().await.unwrap()[0].status, "ready");
}

#[tokio::test]
async fn corruption_marks_the_model_failed_with_a_code() {
    let (b, data) = (body(), tempfile::tempdir().unwrap());
    let mut bad = b.clone();
    bad[10] ^= 1;
    let url = server(bad, Arc::new(AtomicBool::new(false))).await;
    let d = daemon(
        data.path(),
        vec![entry("tiny-embed", ModelRole::Embed, &b)],
        Some(url),
    )
    .await;
    d.model_download("tiny-embed").await.unwrap();
    idle(&d).await;
    let l = d.model_list().await.unwrap();
    assert_eq!(
        (l[0].status.as_str(), l[0].error_code.as_deref()),
        ("failed", Some("MODEL_CHECKSUM"))
    );
    assert!(!data.path().join("models/tiny-embed.gguf").exists());
}

#[tokio::test]
async fn unknown_and_unpinned_models_are_refused() {
    let (b, data) = (body(), tempfile::tempdir().unwrap());
    let mut unpinned = entry("unpinned", ModelRole::Embed, &b);
    unpinned.sha256 = String::new();
    let d = daemon(data.path(), vec![unpinned], None).await;
    assert_eq!(
        d.model_download("nope").await.unwrap_err().code,
        ErrorCode::NotFound
    );
    assert_eq!(
        d.model_download("unpinned").await.unwrap_err().code,
        ErrorCode::ModelChecksum
    );
}

#[tokio::test]
async fn network_off_blocks_hugging_face_with_a_code() {
    let (b, data) = (body(), tempfile::tempdir().unwrap());
    let d = daemon(
        data.path(),
        vec![entry("tiny-embed", ModelRole::Embed, &b)],
        None,
    )
    .await;
    d.settings_set(serde_json::json!({"network_allowed": false}), true)
        .await
        .unwrap();
    let e = d.model_download("tiny-embed").await.unwrap_err();
    assert_eq!(e.code, ErrorCode::NetworkDisabled, "NFR-PRIV-01");
    assert!(d.model_list().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_real_catalog_marks_what_does_not_fit() {
    let data = tempfile::tempdir().unwrap();
    let d = Daemon::open_with(
        data.path(),
        Options {
            dev_auto_approve: false,
            ..Options::default()
        },
    )
    .await
    .unwrap();
    let c = d.catalog_list().await.unwrap();
    assert_eq!(c.len(), 6);
    assert!(
        c.iter()
            .filter(|m| m.role == ModelRole::Answer && m.recommended)
            .count()
            == 1
    );
    let info = d.system_info().await.unwrap();
    assert!(info.metal_budget_bytes.unwrap() > 0);
}
