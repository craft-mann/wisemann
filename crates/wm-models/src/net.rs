//! The one place outbound network access is decided (NFR-PRIV-01). Everything that talks to the network
//! builds its client here, so the allow-list can't be bypassed by a stray `reqwest::get`.
//!
//! Allowed: Hugging Face (and its CDN redirect hosts) over HTTPS, only when the user allows network
//! access; the one GitHub releases URL of this project (the opt-in update check, FR-SET-08), under the same
//! condition; and loopback addresses (LM Studio, Ollama, tests), always.

use url::{Host, Url};
use wm_types::{AppError, ErrorCode};

fn is_loopback(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(d) => *d == "localhost",
        Host::Ipv4(a) => a.is_loopback(),
        Host::Ipv6(a) => a.is_loopback(),
    }
}

fn is_hugging_face(domain: &str) -> bool {
    let d = domain.to_ascii_lowercase();
    ["huggingface.co", "hf.co"]
        .iter()
        .any(|h| d == *h || d.ends_with(&format!(".{h}")))
}

/// The only address the update check may read: the newest release of this project (FR-SET-08).
pub const RELEASES_URL: &str = "https://api.github.com/repos/craft-mann/wisemann/releases/latest";

fn is_releases_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("api.github.com")
        && url.port().is_none()
        && url.path() == "/repos/craft-mann/wisemann/releases/latest"
        && url.query().is_none()
}

/// Why `url` may or may not be fetched. `network_allowed` is the user's "Allow network access" setting.
pub fn check(url: &Url, network_allowed: bool) -> Result<(), AppError> {
    let Some(host) = url.host() else {
        return Err(AppError::new(ErrorCode::NetworkDisabled, "no host"));
    };
    if is_loopback(&host) {
        return Ok(());
    }
    if is_releases_url(url) {
        return if network_allowed {
            Ok(())
        } else {
            Err(AppError::new(
                ErrorCode::NetworkDisabled,
                "network access is off",
            ))
        };
    }
    match host {
        Host::Domain(d) if is_hugging_face(d) && url.scheme() == "https" => {
            if network_allowed {
                Ok(())
            } else {
                Err(AppError::new(
                    ErrorCode::NetworkDisabled,
                    "network access is off",
                ))
            }
        }
        _ => Err(AppError::new(
            ErrorCode::NetworkDisabled,
            format!("{} is not on the allow-list", url.host_str().unwrap_or("?")),
        )),
    }
}

/// An HTTP client that re-checks the allow-list on every redirect hop, so an allowed host can't send us
/// somewhere else.
pub fn client(network_allowed: bool) -> reqwest::Client {
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= 8 {
            return attempt.error("too many redirects");
        }
        match check(attempt.url(), network_allowed) {
            Ok(()) => attempt.follow(),
            Err(e) => attempt.error(e.detail),
        }
    });
    reqwest::Client::builder()
        .redirect(policy)
        .user_agent(concat!("WiseMann/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("static client configuration")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ok(u: &str, allowed: bool) -> bool {
        check(&Url::parse(u).unwrap(), allowed).is_ok()
    }

    #[test]
    fn hugging_face_needs_https_and_the_setting() {
        assert!(ok(
            "https://huggingface.co/Qwen/x/resolve/main/a.gguf",
            true
        ));
        assert!(ok("https://cas-bridge.xethub.hf.co/x", true));
        assert!(
            !ok("https://huggingface.co/x", false),
            "network setting off"
        );
        assert!(!ok("http://huggingface.co/x", true), "plain http");
    }

    #[test]
    fn everything_else_is_refused_even_look_alikes() {
        for u in [
            "https://example.com/",
            "https://evilhuggingface.co/",
            "https://huggingface.co.evil.com/",
            "https://hf.co.evil.com/",
            "https://1.2.3.4/",
        ] {
            assert!(!ok(u, true), "{u}");
        }
    }

    #[test]
    fn only_the_releases_url_of_this_project_is_open_on_github() {
        assert!(ok(super::RELEASES_URL, true));
        assert!(!ok(super::RELEASES_URL, false), "network setting off");
        for u in [
            "https://api.github.com/repos/craft-mann/wisemann/releases",
            "https://api.github.com/repos/craft-mann/wisemann/releases/latest?x=1",
            "https://api.github.com/repos/other/wisemann/releases/latest",
            "https://api.github.com/user",
            "https://github.com/craft-mann/wisemann/releases/latest",
            "http://api.github.com/repos/craft-mann/wisemann/releases/latest",
            "https://api.github.com:8443/repos/craft-mann/wisemann/releases/latest",
            "https://api.github.com.evil.com/repos/craft-mann/wisemann/releases/latest",
        ] {
            assert!(!ok(u, true), "{u}");
        }
    }

    #[test]
    fn loopback_is_always_allowed_for_local_engines() {
        for u in [
            "http://127.0.0.1:1234/v1",
            "http://localhost:11434/",
            "http://[::1]:8080/",
        ] {
            assert!(ok(u, false), "{u}");
        }
        assert!(!ok("http://192.168.1.5:1234/", true), "LAN is not loopback");
    }
}
