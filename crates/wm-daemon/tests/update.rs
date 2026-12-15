//! FR-SET-08: the opt-in update check. Off means no request at all; on means one request a day to the releases
//! address (here a loopback server stands in for GitHub), and a newer release shows as available.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use wm_core::Backend;
use wm_daemon::{Daemon, Options};

/// Answers every request with a release `tag`, counting how many arrive.
async fn releases(tag: &'static str) -> (String, Arc<AtomicUsize>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}/repos/craft-mann/wisemann/releases/latest",
        l.local_addr().unwrap()
    );
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = l.accept().await.unwrap();
            let h = h.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let _ = s.read(&mut buf).await;
                h.fetch_add(1, Ordering::SeqCst);
                let body = format!(
                    r#"{{"tag_name":"{tag}","html_url":"https://github.com/craft-mann/wisemann/releases/tag/{tag}"}}"#
                );
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(body.as_bytes()).await;
            });
        }
    });
    (url, hits)
}

async fn daemon(url: &str) -> (tempfile::TempDir, Arc<Daemon>) {
    let dir = tempfile::tempdir().unwrap();
    let d = Daemon::open_with(
        dir.path(),
        Options {
            update_url: Some(url.to_owned()),
            ..Options::default()
        },
    )
    .await
    .unwrap();
    (dir, d)
}

#[tokio::test]
async fn off_by_default_and_off_means_no_request() {
    let (url, hits) = releases("v99.0.0").await;
    let (_dir, d) = daemon(&url).await;
    let s = d.update_status().await.unwrap();
    assert!(!s.enabled && !s.available && s.latest.is_none() && s.url.is_none());
    assert_eq!(
        hits.load(Ordering::SeqCst),
        0,
        "no request while the switch is off"
    );
}

#[tokio::test]
async fn on_asks_once_a_day_and_reports_a_newer_release() {
    let (url, hits) = releases("v99.0.0").await;
    let (_dir, d) = daemon(&url).await;
    d.settings_set(json!({"update_check": true}), true)
        .await
        .unwrap();
    let s = d.update_status().await.unwrap();
    assert!(s.enabled && s.available);
    assert_eq!(s.latest.as_deref(), Some("99.0.0"));
    assert!(s.url.unwrap().ends_with("/tag/v99.0.0"));
    assert_eq!(s.current, env!("CARGO_PKG_VERSION"));
    // Asking again the same day answers from the saved result.
    d.update_status().await.unwrap();
    d.update_status().await.unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    // Turning it off hides the result and sends nothing.
    d.settings_set(json!({"update_check": false}), true)
        .await
        .unwrap();
    let s = d.update_status().await.unwrap();
    assert!(!s.enabled && !s.available && s.latest.is_none());
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn the_same_or_an_older_release_is_not_an_update() {
    let (url, _hits) = releases("v0.0.1").await;
    let (_dir, d) = daemon(&url).await;
    d.settings_set(json!({"update_check": true}), true)
        .await
        .unwrap();
    let s = d.update_status().await.unwrap();
    assert!(s.enabled && !s.available);
    assert_eq!(s.latest.as_deref(), Some("0.0.1"));
}

#[tokio::test]
async fn network_access_off_blocks_the_check_too() {
    let (url, hits) = releases("v99.0.0").await;
    let (_dir, d) = daemon(&url).await;
    d.settings_set(
        json!({"update_check": true, "network_allowed": false}),
        true,
    )
    .await
    .unwrap();
    let s = d.update_status().await.unwrap();
    assert!(s.enabled && !s.available && s.latest.is_none());
    assert_eq!(hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_failed_check_says_why_and_is_tried_again_next_time() {
    // Nothing listens here: the check fails, and the status carries the reason instead of staying silent.
    let (_dir, d) = daemon("http://127.0.0.1:9/repos/craft-mann/wisemann/releases/latest").await;
    d.settings_set(json!({"update_check": true}), true)
        .await
        .unwrap();
    let s = d.update_status().await.unwrap();
    assert!(s.enabled && !s.available && s.latest.is_none());
    assert!(s.error.is_some_and(|e| !e.is_empty()));
}

#[tokio::test]
async fn an_answer_kept_from_an_older_app_is_asked_again() {
    let (url, hits) = releases("v99.0.0").await;
    let (dir, d) = daemon(&url).await;
    d.settings_set(json!({"update_check": true}), true)
        .await
        .unwrap();
    // What 0.2.3 left behind a minute ago: its own answer, written without the asking version.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    std::fs::write(
        dir.path().join("update-check.json"),
        format!(r#"[{now},"0.2.3","https://example.invalid/old"]"#),
    )
    .unwrap();
    let s = d.update_status().await.unwrap();
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "the old answer is not trusted"
    );
    assert!(s.available && s.latest.as_deref() == Some("99.0.0"));
    d.update_status().await.unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 1, "then once a day again");
}
