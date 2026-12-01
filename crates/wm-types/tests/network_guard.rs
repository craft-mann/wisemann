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
