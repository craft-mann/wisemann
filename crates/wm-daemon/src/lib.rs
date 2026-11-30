//! The one owner of data and models. M1 adds the store, typed settings, agent clients and the
//! confirmation queue behind the `Backend` trait; later milestones add ingestion, models and answers.

mod confirm;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use wm_core::{ActionDef, Backend};
use wm_ipc::Peer;
use wm_store::{ClientKey, SettingsFile, Store};
use wm_types::{
    ActivityEntry, AgentClient, AgentStatus, AppResult, Confirmation, Origin, Settings, SystemInfo,
};

pub use confirm::Confirmations;

pub struct Options {
    /// How long a Confirm-tier call waits for the user (FR-AGT-07: 5 minutes).
    pub confirm_timeout: Duration,
    /// Development only: approve every new client and every confirmation. Honoured in debug builds
    /// when `WISEMANN_DEV_AUTO_APPROVE=1`; release builds ignore it.
    pub dev_auto_approve: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            confirm_timeout: Duration::from_secs(300),
            dev_auto_approve: cfg!(debug_assertions)
                && std::env::var("WISEMANN_DEV_AUTO_APPROVE").is_ok_and(|v| v == "1"),
        }
    }
}

pub struct Daemon {
    data_dir: PathBuf,
    store: Store,
    settings: SettingsFile,
    confirmations: Confirmations,
    dev_auto_approve: bool,
}

impl Daemon {
    pub async fn open(data_dir: impl Into<PathBuf>) -> AppResult<Arc<Daemon>> {
        Self::open_with(data_dir, Options::default()).await
    }

    pub async fn open_with(data_dir: impl Into<PathBuf>, opts: Options) -> AppResult<Arc<Daemon>> {
        let data_dir = data_dir.into();
        let store = Store::open(&data_dir.join("wisemann.db")).await?;
        store.prune_activity().await?;
        if opts.dev_auto_approve {
            eprintln!("wm-daemon: DEV AUTO-APPROVE is on (debug build): every client and confirmation is allowed");
        }
        Ok(Arc::new(Daemon {
            settings: SettingsFile::new(&data_dir),
            data_dir,
            store,
            confirmations: Confirmations::new(opts.confirm_timeout),
            dev_auto_approve: opts.dev_auto_approve,
        }))
    }

    pub fn store(&self) -> &Store {
        &self.store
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

/// The executable behind a process id, as the kernel knows it (a client can't fake this the way it can
/// fake its declared name). Uses `proc_pidpath`, which also works inside the app sandbox.
fn exe_path(pid: Option<i32>) -> String {
    pid.and_then(|p| libproc::proc_pid::pidpath(p).ok())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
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
            agent_access: self.settings.load().agent_access,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            data_dir: self.data_dir.display().to_string(),
        })
    }

    async fn settings_get(&self) -> AppResult<Settings> {
        Ok(self.settings.load())
    }

    async fn settings_set(&self, patch: Value, from_app: bool) -> AppResult<Settings> {
        self.settings.update(&patch, from_app)
    }

    async fn agent_client_list(&self) -> AppResult<Vec<AgentClient>> {
        self.store.list_clients().await
    }

    async fn agent_client_approve(&self, id: &str, allow_read: bool) -> AppResult<()> {
        self.store.approve_client(id, allow_read).await
    }

    async fn agent_client_remove(&self, id: &str) -> AppResult<()> {
        self.store.remove_client(id).await
    }

    async fn agent_activity_list(&self, limit: u32) -> AppResult<Vec<ActivityEntry>> {
        self.store.list_activity(limit).await
    }

    async fn agent_activity_clear(&self) -> AppResult<()> {
        self.store.clear_activity().await
    }

    async fn confirmation_list(&self) -> AppResult<Vec<Confirmation>> {
        Ok(self.confirmations.list())
    }

    async fn confirmation_answer(&self, id: &str, allow: bool) -> AppResult<()> {
        self.confirmations.answer(id, allow)
    }

    fn settings_now(&self) -> Settings {
        self.settings.load()
    }

    async fn client_for(&self, name: &str, pid: Option<i32>) -> AppResult<AgentClient> {
        let c = self
            .store
            .touch_client(&ClientKey {
                name: name.to_owned(),
                path: exe_path(pid),
            })
            .await?;
        if self.dev_auto_approve && !c.approved {
            self.store.approve_client(&c.id, true).await?;
            return self
                .store
                .touch_client(&ClientKey {
                    name: c.name,
                    path: c.path,
                })
                .await;
        }
        Ok(c)
    }

    async fn confirm(&self, client: &AgentClient, action: &ActionDef, params: &Value) -> bool {
        if self.dev_auto_approve {
            return true;
        }
        self.confirmations
            .request(&client.name, action.name, params)
            .await
    }

    async fn log_activity(&self, client: &str, action: &str, result: &str) {
        let _ = self.store.log_activity(client, action, result).await;
    }
}

/// Socket clients are agents or scripts: every call goes through the permission gate.
#[async_trait::async_trait]
impl wm_ipc::Handler for Daemon {
    async fn handle(&self, peer: &Peer, method: &str, params: Value) -> AppResult<Value> {
        let origin = Origin::Socket {
            client: peer.name.clone().unwrap_or_else(|| "unknown".into()),
            pid: peer.pid,
        };
        wm_core::call(self, &origin, method, params).await
    }
}
