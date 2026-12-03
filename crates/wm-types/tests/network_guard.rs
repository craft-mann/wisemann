//! FR-SET-04 / NFR-PRIV: only two places may open outbound connections.
//! `wm-models` (downloads, host allow-list in `net.rs`) and `wm-engine-http`
//! (the user's own LM Studio or Ollama, local by default). Any other crate that
//! pulls in an HTTP client fails here, so a new network path cannot slip in unseen.

use std::{fs, path::Path};

const HTTP_CLIENTS: &[&str] = &[
    "reqwest",
    "hyper",
    "ureq",
    "isahc",
    "surf",
    "attohttpc",
    "curl",
];
const ALLOWED: &[&str] = &["wm-models", "wm-engine-http"];

#[test]
fn only_the_two_network_crates_depend_on_an_http_client() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut offenders = vec![];
    for dir in ["crates", "apps"] {
        for entry in fs::read_dir(root.join(dir)).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(manifest) = fs::read_to_string(entry.path().join("Cargo.toml")) else {
                continue;
            };
            let deps = manifest.split("[dev-dependencies]").next().unwrap_or("");
            let uses = HTTP_CLIENTS.iter().any(|c| {
                deps.lines().any(|l| {
                    l.trim_start().starts_with(&format!("{c} "))
                        || l.trim_start().starts_with(&format!("{c}="))
                })
            });
            if uses && !ALLOWED.contains(&name.as_str()) {
                offenders.push(name);
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "unexpected HTTP client in: {offenders:?}"
    );
}

/// The in-app viewer (PDF.js) must stay offline: the file arrives as bytes from the app, so the viewer's own script
/// uses no network API, PDF.js runs with scripting and eval off, and the app's content-security policy opens no
/// remote origin. (A run in a browser against the built app confirmed the page makes only same-origin requests.)
#[test]
fn the_viewer_makes_no_network_requests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let js = fs::read_to_string(root.join("apps/ui/viewer/viewer.js")).unwrap();
    for api in [
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "sendBeacon",
        "EventSource",
        "http://",
        "https://",
    ] {
        assert!(!js.contains(api), "viewer.js uses `{api}`");
    }
    for option in ["isEvalSupported: false", "enableScripting: false"] {
        assert!(js.contains(option), "viewer.js must set `{option}`");
    }
    let conf = fs::read_to_string(root.join("apps/desktop/tauri.conf.json")).unwrap();
    let csp = conf
        .lines()
        .find(|l| l.contains("\"csp\""))
        .expect("a content-security policy");
    assert!(
        !csp.contains(" 'unsafe-eval'") && !csp.contains("https:"),
        "the content-security policy must stay closed"
    );
    assert!(
        csp.contains("worker-src 'self'"),
        "the viewer's worker is served by the app itself"
    );
}
