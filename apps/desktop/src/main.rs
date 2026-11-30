//! WiseMann desktop app: the composition root. It embeds the daemon in-process and exposes one
//! generic `action` command that runs any `wm-core` action (the UI is a client of the same layer as
//! the CLI and MCP server). It also serves the local socket so those clients can reach it.

use std::sync::Arc;

use serde_json::Value;
use tauri::State;
use wm_daemon::Daemon;
use wm_types::AppError;

/// Desktop calls bypass the agent gate: the user is at the keyboard.
#[tauri::command]
async fn action(
    daemon: State<'_, Arc<Daemon>>,
    name: String,
    params: Option<Value>,
) -> Result<Value, AppError> {
    wm_core::dispatch(&**daemon, &name, params.unwrap_or(Value::Null)).await
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let data = wm_ipc::data_dir();
            std::fs::create_dir_all(&data)?;
            let daemon = Daemon::new(data);
            let serving = daemon.clone();
            tauri::async_runtime::spawn(async move {
                // Another daemon already owns the socket: the app still works in-process.
                if let Err(e) = serving.serve(&wm_ipc::socket_path()).await {
                    eprintln!("wisemann: socket not served: {e}");
                }
            });
            tauri::Manager::manage(app, daemon);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![action])
        .run(tauri::generate_context!())
        .expect("error while running WiseMann");
}
