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

/// `agent_status` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatus {
    pub agent_access: bool,
    pub version: String,
    pub data_dir: String,
}
