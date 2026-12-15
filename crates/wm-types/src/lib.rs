//! Shared payload types. Compiled for the native core and the WASM UI, so the contract can't drift.

use serde::{Deserialize, Serialize};

/// Error codes shared by the UI, CLI and MCP (spec 02, "Errors", plus the agent codes in spec 04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    ModelMissing,
    ModelOom,
    ModelChecksum,
    EngineUnreachable,
    DiskFull,
    NetworkDisabled,
    FileLocked,
    PdfEncrypted,
    UnsupportedType,
    NoTextLayer,
    PermissionDenied,
    IndexCorrupt,
    Cancelled,
    Internal,
    InvalidInput,
    NotFound,
    UnknownAction,
    AgentAccessOff,
    ClientNotApproved,
    ConfirmationDenied,
}

impl ErrorCode {
    /// CLI exit code (spec 04, "CLI sketch").
    pub fn exit_code(self) -> u8 {
        use ErrorCode::*;
        match self {
            Internal => 1,
            InvalidInput | UnknownAction => 2,
            NotFound => 3,
            PermissionDenied | FileLocked | PdfEncrypted | UnsupportedType | NoTextLayer => 4,
            ModelMissing | ModelOom | ModelChecksum | EngineUnreachable => 5,
            DiskFull | NetworkDisabled => 6,
            Cancelled | ConfirmationDenied => 7,
            IndexCorrupt => 1,
            AgentAccessOff | ClientNotApproved => 20,
        }
    }

    /// The wire name, e.g. `AGENT_ACCESS_OFF`.
    pub fn as_str(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "INTERNAL".into())
    }
}

/// `{ code, detail }`. The UI maps `code` to Fluent strings; `detail` is for logs only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{code:?}: {detail}")]
pub struct AppError {
    pub code: ErrorCode,
    pub detail: String,
}

impl AppError {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// Permission tier of an action (spec 04, "Tiers").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    /// Metadata only, no side effects beyond reads.
    Free,
    /// Returns document or history text.
    ReadContent,
    /// Changes state; needs an on-screen confirmation.
    Confirm,
    /// Never available to agents.
    Blocked,
}

/// `system_info` result (spec 02, "Commands").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemInfo {
    pub chip: String,
    pub memory_bytes: u64,
    /// Filled by the model milestone (Metal `recommendedMaxWorkingSetSize`).
    pub metal_budget_bytes: Option<u64>,
    pub disk_free_bytes: Option<u64>,
    pub macos_version: String,
}

/// `update_status` result (FR-SET-08). `available` is true only when the newest release is newer than `current`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateStatus {
    /// The "Check for updates" setting.
    pub enabled: bool,
    pub current: String,
    /// The newest release seen on the last check, if any check has succeeded.
    pub latest: Option<String>,
    /// Where to read about it (the release page); nothing is downloaded.
    pub url: Option<String>,
    pub available: bool,
    /// Unix seconds of the last successful check.
    pub checked_at: Option<i64>,
    /// Why the latest attempt failed (no document text, only the network error), or `None` when it did not.
    pub error: Option<String>,
}

/// `agent_status` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatus {
    pub agent_access: bool,
    pub version: String,
    pub data_dir: String,
}

// ---------------------------------------------------------------------------------------------
// Settings (spec 02 `settings_get` / `settings_set`, spec 04 agent settings)
// ---------------------------------------------------------------------------------------------

use std::collections::BTreeMap;

/// Colour theme. `System` follows macOS, live (FR-SET-01).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

impl Theme {
    /// Value of `data-theme` on `<html>`; `None` removes the attribute so the OS decides.
    pub fn html_attr(self) -> Option<&'static str> {
        match self {
            Theme::Light => Some("light"),
            Theme::Dark => Some("dark"),
            Theme::System => None,
        }
    }
}

/// UI language (FR-SET-02).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Locale {
    #[default]
    En,
    Vi,
}

impl Locale {
    /// Value of `lang` on `<html>`.
    pub fn html_lang(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Vi => "vi",
        }
    }

    /// `vi`, `vi_VN.UTF-8`, `en-US` … anything else is English.
    pub fn from_tag(tag: &str) -> Locale {
        if tag.to_ascii_lowercase().starts_with("vi") {
            Locale::Vi
        } else {
            Locale::En
        }
    }
}

/// What an agent may do with one action, set by the user per action (FR-AGT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolPolicy {
    /// Run without asking.
    Allow,
    /// Ask on screen every time.
    Ask,
    /// Never.
    Block,
}

/// All settings. Stored in `settings.json`; unknown keys are ignored and missing ones take defaults,
/// so older and newer versions can share a data folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub locale: Locale,
    pub open_at_login: bool,
    pub menu_bar: bool,
    /// Global shortcut for the quick-ask window, e.g. `Alt+Space`.
    pub global_shortcut: String,
    /// "Allow network access": model downloads only (NFR-PRIV-01). Localhost engines always work.
    pub network_allowed: bool,
    /// "Check for updates" (FR-SET-08): once a day at most, one request to the GitHub releases API for this
    /// project, never an install. Off by default; needs `network_allowed` as well.
    pub update_check: bool,
    /// Default for new collections (FR-ASK-04).
    pub strict_default: bool,
    /// Careful mode: the model reads each cited answer once more against its passages and the answer is dropped
    /// when it does not hold. A couple of seconds slower; turn it off for faster answers that may accept a
    /// wrong premise in the question. On by default.
    pub careful: bool,
    /// The answer model to use when a question names none (the Models screen's "Use this model"). `None`
    /// means the built-in preference: Qwen3 8B, then 4B, then whatever is installed.
    pub answer_model: Option<String>,
    /// Master switch for the CLI, MCP and other apps (FR-AGT-04). Off by default.
    pub agent_access: bool,
    /// Per-action overrides of the default tier behaviour (FR-AGT-05). Keyed by action name.
    pub tool_policy: BTreeMap<String, ToolPolicy>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: Theme::System,
            locale: Locale::En,
            open_at_login: false,
            menu_bar: true,
            global_shortcut: "Alt+Space".into(),
            network_allowed: true,
            update_check: false,
            strict_default: true,
            careful: true,
            answer_model: None,
            agent_access: false,
            tool_policy: BTreeMap::new(),
        }
    }
}

/// Keys only the desktop app (the user at the keyboard) may change (spec 04: agents can't change
/// their own permissions).
pub const AGENT_SETTING_KEYS: &[&str] = &["agent_access", "tool_policy"];

// ---------------------------------------------------------------------------------------------
// Callers, agent clients, activity (spec 04)
// ---------------------------------------------------------------------------------------------

/// Where a call comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The desktop app, in process: the user is at the keyboard.
    Desktop,
    /// A client on the local socket: the CLI, the MCP server, a script or an agent.
    Socket { client: String, pid: Option<i32> },
}

/// An app or script that connected to the socket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentClient {
    pub id: String,
    /// Declared in `hello`, e.g. `wisemann-cli`, `mcp`.
    pub name: String,
    /// Executable path of the process, as seen by the daemon.
    pub path: String,
    /// The user approved this client (FR-AGT-06). New clients start unapproved.
    pub approved: bool,
    /// May call "Read content" actions without asking each time.
    pub allow_read: bool,
    pub first_seen: i64,
    pub last_used: Option<i64>,
}

/// One line of the agent activity log (FR-AGT-08). Never holds questions, answers or document text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityEntry {
    pub at: i64,
    pub client: String,
    pub action: String,
    /// An [`ErrorCode`] name, or `OK`.
    pub result: String,
}

/// A Confirm-tier call waiting for the user (FR-AGT-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confirmation {
    pub id: String,
    pub client: String,
    pub action: String,
    /// The call's arguments, so the dialog can show exactly what will run (never logged).
    pub params: serde_json::Value,
    pub requested_at: i64,
    /// The action hands document text to the caller (the "Read content" tier): the dialog warns that
    /// the text may leave this computer.
    #[serde(default)]
    pub reads_content: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_parse_to_utc_midnight_and_junk_is_rejected() {
        assert_eq!(parse_date("1970-01-01"), Some(0));
        assert_eq!(parse_date("2026-12-01"), Some(1_796_083_200));
        assert_eq!(parse_date("2024-02-29"), Some(1_709_164_800));
        for bad in [
            "",
            "2026",
            "2026-13-01",
            "2026-00-10",
            "yesterday",
            "2026-12-xx",
        ] {
            assert_eq!(parse_date(bad), None, "{bad}");
        }
    }

    #[test]
    fn defaults_are_private() {
        let s = Settings::default();
        assert!(!s.agent_access, "FR-AGT-04: agent access is off by default");
        assert!(s.strict_default);
        assert!(s.careful, "careful mode is on by default");
    }

    #[test]
    fn partial_and_future_files_load() {
        let s: Settings = serde_json::from_str(r#"{"theme":"dark","some_future_key":1}"#).unwrap();
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.locale, Locale::En);
        assert_eq!(s.global_shortcut, "Alt+Space");
    }

    #[test]
    fn theme_and_locale_map_to_html_attributes() {
        assert_eq!(Theme::System.html_attr(), None); // FR-SET-01: the OS decides, live
        assert_eq!(Theme::Dark.html_attr(), Some("dark"));
        assert_eq!(Locale::Vi.html_lang(), "vi");
        assert_eq!(Locale::from_tag("vi_VN.UTF-8"), Locale::Vi);
        assert_eq!(Locale::from_tag("fr"), Locale::En);
    }

    #[test]
    fn settings_round_trip() {
        let mut s = Settings::default();
        s.tool_policy.insert("search".into(), ToolPolicy::Ask);
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s, back);
    }
}

// ---- Library: collections, sources and files (M2) ----

/// Numbers shown on a collection (FR-COL-07). They come straight from the database.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionStats {
    pub sources: u32,
    pub files: u32,
    pub passages: u32,
    /// Files waiting or being read right now: progress for FR-COL-06 is `files - pending` of `files`.
    pub pending: u32,
    pub needs_ocr: u32,
    pub failed: u32,
    pub unsupported: u32,
    /// File count per extension-derived type, e.g. `pdf: 12`.
    pub types: std::collections::BTreeMap<String, u32>,
    pub last_indexed: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub strict_citations: bool,
    pub stats: CollectionStats,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub collection_id: String,
    pub path: String,
    /// `folder` or `file`.
    pub kind: String,
    pub recursive: bool,
    pub watching: bool,
}

/// One file in a collection. `status` is `queued`, `indexing`, `ok`, `needs_ocr`, `failed` or
/// `unsupported`; `error_code` says why (`PDF_ENCRYPTED`, `FILE_LOCKED`, `PARSE_FAILED`...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileInfo {
    pub id: String,
    pub source_id: String,
    pub path: String,
    pub mime: String,
    pub size: i64,
    pub status: String,
    pub error_code: Option<String>,
    pub pages: Option<i64>,
    pub passages: i64,
    pub indexed_at: Option<i64>,
}

// ---- Ask filters (FR-ASK-07) ----

/// Narrow what a question may cite: by file type and by when the file was last modified. A filtered question
/// never cites a file outside the filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskFilter {
    /// File extensions without the dot, any case ("pdf", "docx"). Empty means every type.
    #[serde(default)]
    pub types: Vec<String>,
    /// Files last modified at or after this time (unix seconds).
    #[serde(default)]
    pub modified_after: Option<i64>,
    /// Files last modified at or before this time (unix seconds).
    #[serde(default)]
    pub modified_before: Option<i64>,
}

impl AskFilter {
    pub fn is_empty(&self) -> bool {
        self.types.is_empty() && self.modified_after.is_none() && self.modified_before.is_none()
    }
}

/// Midnight UTC at the start of a `YYYY-MM-DD` date, as unix seconds. `None` for anything else.
pub fn parse_date(s: &str) -> Option<i64> {
    let mut parts = s.trim().splitn(3, '-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1970..=9999).contains(&y) {
        return None;
    }
    // Days from civil (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400)
}

// ---- Compare (M5, FR-CMP) ----

/// One column of a comparison: a cited passage, shown as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareColumn {
    /// 1-based column number; the cells and the summary refer to it as `[n]`.
    pub n: u32,
    pub passage_id: String,
    pub file_name: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    pub text: String,
    /// The sentence the answer rested on, as character offsets into `text`.
    pub span_start: u32,
    pub span_end: u32,
    /// Another column's number whose document deletes, replaces or amends this text (FR-CMP-02): the UI
    /// shows this passage struck through with that citation.
    pub superseded_by: Option<u32>,
    /// The passage was recognised from a scan (FR-COL-08).
    #[serde(default)]
    pub recognised: bool,
}

/// What one passage says about one aspect. Only cells the passage supports survive verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareCell {
    /// The column it comes from.
    pub n: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareRow {
    pub aspect: String,
    /// At most one cell per column; a column with no cell says nothing about this aspect.
    pub cells: Vec<CompareCell>,
}

/// Two or three cited passages side by side, with a one-line summary and an aspect table, each cell
/// checked against its passage (FR-CMP-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    pub message_id: String,
    pub title: String,
    /// One verified sentence with `[n]` markers; empty when nothing could be verified.
    pub summary: String,
    pub columns: Vec<CompareColumn>,
    pub rows: Vec<CompareRow>,
    /// Summary sentences and cells that were dropped because their passage did not support them.
    pub removed: u32,
    pub model_id: Option<String>,
    pub latency_ms: u64,
}

// ---- Models (M3) ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelRole {
    Answer,
    Embed,
    Rerank,
}

/// How a model sits in this Mac's memory (spec 02, "Recommendation rule").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    Fits,
    /// Estimate over 80% of the GPU budget: works, but slowly.
    Slow,
    /// Estimate over the whole budget: can't be chosen.
    WontFit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogModel {
    pub id: String,
    pub role: ModelRole,
    pub name: String,
    pub size_bytes: u64,
    /// Memory needed to run it, from the formula in the spec.
    pub estimate_bytes: u64,
    pub fit: Fit,
    /// The context length the estimate assumes (the longest that fits, down to 4,096).
    pub context_tokens: u32,
    pub recommended: bool,
    pub installed: bool,
}

/// `status`: `downloading`, `paused`, `ready`, `failed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledModel {
    pub id: String,
    pub role: ModelRole,
    pub engine: String,
    pub status: String,
    pub size_bytes: u64,
    pub downloaded_bytes: u64,
    pub error_code: Option<String>,
}

// ---- Asking (M4) ----

/// One source card behind a `[n]` in an answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceCard {
    pub n: u32,
    pub passage_id: String,
    pub path: String,
    pub file_name: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    /// The whole passage text, so the UI can show it with the span highlighted.
    pub text: String,
    /// The cited part of `text`, as character offsets.
    pub span_start: u32,
    pub span_end: u32,
    pub verified: bool,
    /// The file changed after this answer was written (its hash differs now).
    pub file_changed: bool,
    /// The passage was recognised from a scan, so its text may contain mistakes (FR-COL-08).
    #[serde(default)]
    pub recognised: bool,
}

/// `document_view` result: where a cited passage sits in its file, and its text. The viewer in the app shows the
/// file itself at `page` with the passage marked; agents get this location and text, never the file's bytes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentView {
    pub passage_id: String,
    pub path: String,
    pub file_name: String,
    /// The file's extension in lower case (`pdf`, `docx`, ...): what kind of viewer it needs.
    pub kind: String,
    /// 1-based page, slide or sheet number, when the parser knows it.
    pub page: Option<u32>,
    /// How many pages the file has, when known.
    pub pages: Option<i64>,
    pub section: Option<String>,
    /// The whole passage text.
    pub text: String,
    /// The file is still where it was indexed. False when it was moved or deleted.
    pub file_exists: bool,
    /// The text was recognised from a scan and may contain mistakes (FR-COL-08).
    #[serde(default)]
    pub recognised: bool,
}

/// One run of a file's text, as the parser read it. App-only (the viewer's whole-file view); agents never get it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocBlock {
    pub text: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    /// `text` is Markdown source.
    pub markdown: bool,
    /// Where this block starts in the file's text, in characters (blocks are joined by a blank line).
    pub start: usize,
}

/// The whole text of a cited passage's file, with the passage's place in it (characters, same offsets as
/// `DocBlock::start`). Empty `blocks` with `changed` set means the file is no longer the one that was indexed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentText {
    pub passage_id: String,
    pub changed: bool,
    pub blocks: Vec<DocBlock>,
    pub mark_start: usize,
    pub mark_end: usize,
}

/// `status` is `complete` or `not_found`. Not found carries no text: WiseMann never invents one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub thread_id: String,
    pub message_id: String,
    pub status: String,
    pub text: String,
    pub citations: Vec<SourceCard>,
    pub removed_sentences: u32,
    pub model_id: Option<String>,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadSummary {
    pub id: String,
    pub collection_id: String,
    pub title: String,
    pub created_at: i64,
    pub messages: u32,
    /// Citations across the thread's answers.
    #[serde(default)]
    pub citations: u32,
    /// The latest answer was "not found".
    #[serde(default)]
    pub not_found: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreadMessage {
    pub id: String,
    /// `user` or `assistant`.
    pub role: String,
    pub content: String,
    pub status: String,
    pub created_at: i64,
    pub citations: Vec<SourceCard>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thread {
    pub summary: ThreadSummary,
    pub messages: Vec<ThreadMessage>,
}
