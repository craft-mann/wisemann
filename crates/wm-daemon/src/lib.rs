//! The one owner of data and models. M0 implements the two starter actions; later milestones add
//! the store, ingestion, models and answers behind the same `Backend` trait.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use serde_json::Value;
use wm_core::Backend;
use wm_ipc::Peer;
use wm_types::{AgentStatus, AppError, AppResult, ErrorCode, SystemInfo};

pub struct Daemon {
    data_dir: PathBuf,
}

impl Daemon {
    pub fn new(data_dir: impl Into<PathBuf>) -> Arc<Daemon> {
        Arc::new(Daemon {
            data_dir: data_dir.into(),
        })
    }

    /// Agent access switch (FR-AGT-04), read on every call so a change applies without restart.
    /// M1 moves this into the typed settings store; the file format stays `{"agent_access": bool}`.
    pub fn agent_access(&self) -> bool {
        std::fs::read_to_string(self.data_dir.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("agent_access").and_then(Value::as_bool))
            .unwrap_or(false)
    }

    /// Bind the socket and serve until the process ends.
    pub async fn serve(self: Arc<Self>, socket: &Path) -> std::io::Result<()> {
        let listener = wm_ipc::bind(socket).await?;
        wm_ipc::serve(listener, self).await;
        Ok(())
    }
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Free space on the volume holding `path`, from `df -k`.
fn disk_free(path: &Path) -> Option<u64> {
    let p = path.ancestors().find(|a| a.exists())?;
    let out = run("df", &["-k", p.to_str()?])?;
    let kb: u64 = out
        .lines()
        .nth(1)?
        .split_whitespace()
        .nth(3)?
        .parse()
        .ok()?;
    Some(kb * 1024)
}

#[async_trait::async_trait]
impl Backend for Daemon {
    async fn system_info(&self) -> AppResult<SystemInfo> {
        Ok(SystemInfo {
            chip: run("sysctl", &["-n", "machdep.cpu.brand_string"])
                .unwrap_or_else(|| "unknown".into()),
            memory_bytes: run("sysctl", &["-n", "hw.memsize"])
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            metal_budget_bytes: None,
            disk_free_bytes: disk_free(&self.data_dir),
            macos_version: run("sw_vers", &["-productVersion"]).unwrap_or_else(|| "unknown".into()),
        })
    }

    async fn agent_status(&self) -> AppResult<AgentStatus> {
        Ok(AgentStatus {
            agent_access: self.agent_access(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            data_dir: self.data_dir.display().to_string(),
        })
    }
}

/// Socket clients are agents or scripts: they pass the gate only when agent access is on.
#[async_trait::async_trait]
impl wm_ipc::Handler for Daemon {
    async fn handle(&self, _peer: &Peer, method: &str, params: Value) -> AppResult<Value> {
        if !self.agent_access() {
            return Err(AppError::new(
                ErrorCode::AgentAccessOff,
                "agent access is off",
            ));
        }
        wm_core::dispatch(self, method, params).await
    }
}
