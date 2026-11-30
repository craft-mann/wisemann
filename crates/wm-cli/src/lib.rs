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
    /// Settings.
    Settings {
        #[command(subcommand)]
        what: SettingsCmd,
    },
    /// Other apps and scripts that use WiseMann.
    Agent {
        #[command(subcommand)]
        what: AgentCmd,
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

#[derive(Subcommand, Debug)]
pub enum SettingsCmd {
    /// Show all settings.
    Get,
    /// Change one setting, e.g. `wisemann settings set theme dark`. WiseMann asks you on screen first.
    Set { key: String, value: String },
}

#[derive(Subcommand, Debug)]
pub enum AgentCmd {
    /// Apps and scripts that have connected, and whether you approved them.
    Clients,
    /// What other apps did recently (never your document text).
    Activity {
        /// How many entries.
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
}

/// A command-line value: JSON when it parses (`true`, `3`, `{"a":1}`), else plain text (`dark`).
fn parse_value(raw: &str) -> serde_json::Value {
    serde_json::from_str(raw).unwrap_or_else(|_| serde_json::Value::String(raw.to_owned()))
}

impl Command {
    /// The registry action behind a command and its parameters, if it is one.
    pub fn request(&self) -> Option<(&'static str, serde_json::Value)> {
        use serde_json::json;
        Some(match self {
            Command::Status => ("agent_status", json!({})),
            Command::System {
                what: SystemCmd::Info,
            } => ("system_info", json!({})),
            Command::Settings {
                what: SettingsCmd::Get,
            } => ("settings_get", json!({})),
            Command::Settings {
                what: SettingsCmd::Set { key, value },
            } => ("settings_set", json!({ key: parse_value(value) })),
            Command::Agent {
                what: AgentCmd::Clients,
            } => ("agent_client_list", json!({})),
            Command::Agent {
                what: AgentCmd::Activity { limit },
            } => ("agent_activity_list", json!({ "limit": limit })),
            _ => return None,
        })
    }

    /// The registry action name only.
    pub fn action(&self) -> Option<&'static str> {
        self.request().map(|(a, _)| a)
    }
}

/// Every command path in the clap tree that is a registry action (not a helper like `completions`).
pub fn action_paths() -> Vec<Vec<String>> {
    use clap::CommandFactory;
    const HELPERS: &[&str] = &["completions", "agent-reference", "daemon", "mcp", "help"];
    fn walk(cmd: &clap::Command, prefix: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
        let subs: Vec<_> = cmd
            .get_subcommands()
            .filter(|c| c.get_name() != "help")
            .collect();
        if subs.is_empty() {
            out.push(prefix.clone());
            return;
        }
        for c in subs {
            prefix.push(c.get_name().to_owned());
            walk(c, prefix, out);
            prefix.pop();
        }
    }
    let mut out = vec![];
    for c in Cli::command()
        .get_subcommands()
        .filter(|c| !HELPERS.contains(&c.get_name()))
    {
        walk(c, &mut vec![c.get_name().to_owned()], &mut out);
    }
    out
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
    let text = |x: &serde_json::Value| x.as_str().unwrap_or("?").to_owned();
    match action {
        "agent_status" => {
            let mut a = wm_i18n::FluentArgs::new();
            a.set("version", text(&v["version"]));
            s.get_args("cli-status-on", Some(&a))
        }
        "system_info" => format!(
            "{}\nmacOS {}\n{} GB memory\n{}",
            text(&v["chip"]),
            text(&v["macos_version"]),
            v["memory_bytes"].as_u64().unwrap_or(0) / 1_073_741_824,
            v["disk_free_bytes"]
                .as_u64()
                .map(|b| format!("{} GB free", b / 1_000_000_000))
                .unwrap_or_default()
        ),
        "settings_get" => v
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(k, x)| format!("{k}: {x}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default(),
        "settings_set" => s.get("cli-settings-changed"),
        "agent_client_list" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|c| {
                    let state = if c["approved"] == true {
                        s.get("cli-client-approved")
                    } else {
                        s.get("cli-client-waiting")
                    };
                    format!("{}  {}  ({state})", text(&c["name"]), text(&c["path"]))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-clients"),
        },
        "agent_activity_list" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|e| {
                    format!(
                        "{}  {}  {}  {}",
                        e["at"],
                        text(&e["client"]),
                        text(&e["action"]),
                        text(&e["result"])
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-activity"),
        },
        _ => serde_json::to_string_pretty(v).unwrap_or_default(),
    }
}
