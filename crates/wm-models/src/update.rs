//! The opt-in update check (FR-SET-08): read the newest release of this project, compare it with the running
//! version, tell the user. It never downloads or installs anything. The request carries no identifiers; the
//! client sends only the app name and version in its `User-Agent`, which GitHub requires.

use wm_types::{AppError, ErrorCode};

use crate::net;

/// What the releases API said about the newest release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The tag without a leading `v`.
    pub version: String,
    pub url: String,
}

/// Ask GitHub for the newest release. `base` replaces the real address in tests (loopback only).
pub async fn latest(network_allowed: bool, base: Option<&str>) -> Result<Release, AppError> {
    let url = url::Url::parse(base.unwrap_or(net::RELEASES_URL))
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?;
    net::check(&url, network_allowed)?;
    let body = net::client(network_allowed)
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(failed)?
        .text()
        .await
        .map_err(failed)?;
    parse_release(&body)
}

/// The error and what caused it ("error sending request: connection refused"), without the address.
fn failed(e: reqwest::Error) -> AppError {
    let e = e.without_url();
    let mut text = e.to_string();
    let mut source = std::error::Error::source(&e);
    while let Some(s) = source {
        text.push_str(": ");
        text.push_str(&s.to_string());
        source = s.source();
    }
    AppError::new(ErrorCode::NetworkDisabled, text)
}

pub fn parse_release(body: &str) -> Result<Release, AppError> {
    let bad = || AppError::new(ErrorCode::Internal, "unexpected release data");
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| bad())?;
    let tag = v["tag_name"].as_str().ok_or_else(bad)?;
    let version = tag.trim_start_matches('v').to_owned();
    if parse_version(&version).is_none() {
        return Err(bad());
    }
    // Only a link to this project's own release page is shown; anything else falls back to the known address.
    let url = v["html_url"]
        .as_str()
        .filter(|u| u.starts_with("https://github.com/craft-mann/wisemann/"))
        .map(str::to_owned)
        .unwrap_or_else(|| "https://github.com/craft-mann/wisemann/releases/latest".to_owned());
    Ok(Release { version, url })
}

fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

/// True when `latest` is a higher version than `current`. A pre-release of the same number is not newer.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("0.2.3", "0.2.4"));
        assert!(is_newer("0.2.9", "0.10.0"));
        assert!(!is_newer("0.2.4", "0.2.4"));
        assert!(!is_newer("0.3.0", "0.2.9"));
        assert!(!is_newer("0.2.4", "garbage"));
    }

    #[test]
    fn a_release_is_read_and_a_foreign_link_is_not_shown() {
        let r = parse_release(
            r#"{"tag_name":"v0.2.5","html_url":"https://github.com/craft-mann/wisemann/releases/tag/v0.2.5","body":"x"}"#,
        )
        .unwrap();
        assert_eq!(r.version, "0.2.5");
        assert!(r.url.ends_with("/tag/v0.2.5"));
        let r =
            parse_release(r#"{"tag_name":"0.2.5","html_url":"https://evil.example/x"}"#).unwrap();
        assert_eq!(
            r.url,
            "https://github.com/craft-mann/wisemann/releases/latest"
        );
        assert!(parse_release(r#"{"tag_name":"nightly"}"#).is_err());
        assert!(parse_release("not json").is_err());
    }
}
