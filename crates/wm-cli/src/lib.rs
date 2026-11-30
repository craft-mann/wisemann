//! `wisemann` command tree. Each leaf maps to a registry action (spec 04); the parity test checks
//! that every registry action has a command here.

use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "wisemann",
    version,
    about = "Ask your documents from the command line. Everything stays on this Mac."
)]
pub struct Cli {
    /// Print the raw JSON result.
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Show whether WiseMann is running and may be used by other apps.
    Status,
    /// This Mac.
    System {
        #[command(subcommand)]
        what: SystemCmd,
    },
    /// Print a Markdown reference of every command and MCP tool.
    AgentReference,
    /// Print shell completions.
    Completions { shell: clap_complete::Shell },
    /// Run the daemon headless.
    Daemon,
    /// Run the MCP server on stdio.
    Mcp,
}

#[derive(Subcommand, Debug)]
pub enum SystemCmd {
    /// Chip, memory and free disk space.
    Info,
}

impl Command {
    /// The registry action behind a command, if it is one.
    pub fn action(&self) -> Option<&'static str> {
        match self {
            Command::Status => Some("agent_status"),
            Command::System {
                what: SystemCmd::Info,
            } => Some("system_info"),
            _ => None,
        }
    }
}

/// CLI paths that exist in the clap tree, e.g. `["system", "info"]`.
pub fn has_path(path: &[&str]) -> bool {
    use clap::CommandFactory;
    let mut cmd = Cli::command();
    for seg in path {
        match cmd.find_subcommand(seg) {
            Some(c) => cmd = c.clone(),
            None => return false,
        }
    }
    true
}

/// Human output for a result. `--json` bypasses this.
pub fn render(action: &str, v: &serde_json::Value, s: &wm_i18n::Strings) -> String {
    match action {
        "agent_status" => {
            let mut a = fluent_args();
            a.set("version", v["version"].as_str().unwrap_or("?").to_owned());
            s.get_args("cli-status-on", Some(&a))
        }
        "system_info" => format!(
            "{}\nmacOS {}\n{} GB memory\n{}",
            v["chip"].as_str().unwrap_or("?"),
            v["macos_version"].as_str().unwrap_or("?"),
            v["memory_bytes"].as_u64().unwrap_or(0) / 1_073_741_824,
            v["disk_free_bytes"]
                .as_u64()
                .map(|b| format!("{} GB free", b / 1_000_000_000))
                .unwrap_or_default()
        ),
        _ => serde_json::to_string_pretty(v).unwrap_or_default(),
    }
}

fn fluent_args() -> wm_i18n::FluentArgs<'static> {
    wm_i18n::FluentArgs::new()
}
