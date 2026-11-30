use std::process::ExitCode;

use clap::{CommandFactory, Parser};
use wm_cli::{render, Cli, Command};
use wm_i18n::Strings;
use wm_types::{AppError, ErrorCode};

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let strings = Strings::new(wm_i18n::locale_from_env());
    match &cli.command {
        Command::Completions { shell } => {
            clap_complete::generate(
                *shell,
                &mut Cli::command(),
                "wisemann",
                &mut std::io::stdout(),
            );
            return ExitCode::SUCCESS;
        }
        Command::AgentReference => {
            print!("{}", wm_core::agent_reference(|k| strings.get(k)));
            return ExitCode::SUCCESS;
        }
        Command::Daemon => return exec_sibling("wm-daemon"),
        Command::Mcp => return exec_sibling("wm-mcp"),
        _ => {}
    }
    let (action, params) = cli
        .command
        .request()
        .expect("every other command is an action");
    match call(action, params).await {
        Ok(v) => {
            if cli.json {
                println!("{}", serde_json::to_string(&v).unwrap_or_default());
            } else {
                println!("{}", render(action, &v, &strings));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            let msg = match e.code {
                ErrorCode::AgentAccessOff => strings.get("cli-agent-access-off"),
                ErrorCode::ConfirmationDenied | ErrorCode::PermissionDenied => {
                    strings.get("cli-denied")
                }
                ErrorCode::NotFound if e.detail.starts_with("daemon") => {
                    strings.get("cli-not-running")
                }
                ErrorCode::ClientNotApproved => strings.get("cli-denied"),
                _ => format!("{}: {}", e.code.as_str(), e.detail),
            };
            if cli.json {
                println!("{}", serde_json::to_string(&e).unwrap_or_default());
            }
            eprintln!("{msg}");
            ExitCode::from(e.code.exit_code())
        }
    }
}

async fn call(action: &str, params: serde_json::Value) -> Result<serde_json::Value, AppError> {
    let mut c = wm_ipc::Client::connect_default("wisemann-cli").await?;
    c.call(action, params).await
}

/// Run a binary installed next to this one (`Contents/MacOS` in the bundle), else from PATH.
fn exec_sibling(name: &str) -> ExitCode {
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)));
    let program = sibling
        .filter(|p| p.exists())
        .unwrap_or_else(|| name.into());
    match std::process::Command::new(program).status() {
        Ok(s) => ExitCode::from(s.code().unwrap_or(1) as u8),
        Err(e) => {
            eprintln!("{name}: {e}");
            ExitCode::from(1)
        }
    }
}
