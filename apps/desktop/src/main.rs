//! WiseMann desktop app: the composition root. It embeds the daemon in-process and exposes one
//! generic `action` command that runs any `wm-core` action (the UI is a client of the same layer as
//! the CLI and MCP server). It also serves the local socket so those clients can reach it.

use std::sync::Arc;

use serde_json::Value;
use tauri::State;
use wm_daemon::Daemon;
use wm_types::{AppError, Origin};

/// Desktop calls bypass the agent gate: the user is at the keyboard.
#[tauri::command]
async fn action(
    daemon: State<'_, Arc<Daemon>>,
    name: String,
    params: Option<Value>,
) -> Result<Value, AppError> {
    wm_core::call(
        &**daemon,
        &Origin::Desktop,
        &name,
        params.unwrap_or(Value::Null),
    )
    .await
}

/// The system file picker (a UI-only helper: it returns paths, the actual work is `source_add`).
/// `folder` picks one folder; otherwise one or more files. Empty when the user cancels.
#[tauri::command]
async fn pick_paths(app: tauri::AppHandle, folder: bool) -> Result<Vec<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let paths = tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file();
        if folder {
            dialog
                .blocking_pick_folder()
                .into_iter()
                .collect::<Vec<_>>()
        } else {
            dialog.blocking_pick_files().unwrap_or_default()
        }
    })
    .await
    .map_err(|e| AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
    Ok(paths
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data = wm_ipc::data_dir();
            std::fs::create_dir_all(&data)?;
            let daemon =
                tauri::async_runtime::block_on(Daemon::open(data)).map_err(|e| e.to_string())?;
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
        .invoke_handler(tauri::generate_handler![action, pick_paths])
        .run(tauri::generate_context!())
        .expect("error while running WiseMann");
}
