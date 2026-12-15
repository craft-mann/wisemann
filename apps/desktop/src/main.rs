//! WiseMann desktop app: the composition root. It embeds the daemon in-process and exposes one
//! generic `action` command that runs any `wm-core` action (the UI is a client of the same layer as
//! the CLI and MCP server). It also serves the local socket so those clients can reach it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

mod system;

use serde_json::Value;
use tauri::{Emitter, State};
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

/// Answers being made right now, so Stop can reach them: request id -> its cancel flag.
#[derive(Default)]
struct Asking(Mutex<HashMap<String, Arc<AtomicBool>>>);

/// `ask`, streamed (FR-ASK-02). The window gets `ask-progress` events while the model writes its draft
/// (`piece`) and when sources are being checked (`phase`); the command returns the finished, verified answer
/// (or the verified part of it when stopped). The draft is only ever a draft: the answer replaces it.
// Tauri injects the handle and the managed state; the rest are the command's own arguments.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn ask_stream(
    app: tauri::AppHandle,
    daemon: State<'_, Arc<Daemon>>,
    asking: State<'_, Asking>,
    request: String,
    collection: String,
    question: String,
    thread: Option<String>,
    filter: Option<wm_types::AskFilter>,
) -> Result<wm_types::Answer, AppError> {
    let cancel = Arc::new(AtomicBool::new(false));
    asking
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(request.clone(), cancel.clone());
    let (a1, r1) = (app.clone(), request.clone());
    let (a2, r2) = (app, request.clone());
    let hooks = wm_daemon::AskHooks {
        on_piece: Some(Arc::new(move |p: &str| {
            let _ = a1.emit(
                "ask-progress",
                serde_json::json!({ "request": r1, "kind": "piece", "data": p }),
            );
        })),
        on_phase: Some(Arc::new(
            move |p: &'static str, detail: serde_json::Value| {
                // The window reads `data` as a JSON object: the stage name and whatever it knows about it.
                let mut data = detail;
                data["phase"] = p.into();
                let _ = a2.emit(
                    "ask-progress",
                    serde_json::json!({ "request": r2, "kind": "phase", "data": data.to_string() }),
                );
            },
        )),
        cancel: Some(cancel),
    };
    let result = daemon
        .ask_with(
            &collection,
            &question,
            thread.as_deref(),
            None,
            &filter.unwrap_or_default(),
            hooks,
        )
        .await;
    asking
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&request);
    result
}

/// Stop an answer in progress. Unknown or finished requests are ignored.
#[tauri::command]
fn ask_cancel(asking: State<'_, Asking>, request: String) {
    if let Some(flag) = asking
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&request)
    {
        flag.store(true, Ordering::SeqCst);
    }
}

/// Hide the quick-ask window (Esc, or its close button).
#[tauri::command]
fn hide_quick(app: tauri::AppHandle) {
    system::hide_quick(&app);
}

/// Bring the main window forward, optionally to a conversation or to the models screen.
#[tauri::command]
fn open_main(
    app: tauri::AppHandle,
    view: Option<String>,
    collection: Option<String>,
    thread: Option<String>,
) {
    system::open_main(&app, view, collection, thread);
}

/// Re-apply the settings that live outside the window: the shortcut, the menu-bar icon, open at login.
#[tauri::command]
fn apply_system_settings(app: tauri::AppHandle, daemon: State<'_, Arc<Daemon>>) {
    system::apply(&app, &wm_core::Backend::settings_now(&**daemon));
}

/// Open an indexed file in its default app ("Open at this passage"). Only files WiseMann has indexed can be
/// opened this way, whatever the window asks for. macOS offers no way to open Preview at a page without the
/// Accessibility permission, so the page stays on the source card.
#[tauri::command]
async fn open_path(daemon: State<'_, Arc<Daemon>>, path: String) -> Result<(), AppError> {
    if !daemon.store().file_known(&path).await? {
        return Err(AppError::new(wm_types::ErrorCode::NotFound, "file"));
    }
    std::process::Command::new("open")
        .arg("--")
        .arg(&path)
        .spawn()
        .map_err(|e| AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
    Ok(())
}

/// The largest file the in-app viewer will load (it is read into memory and handed to the page).
const VIEWER_MAX_BYTES: u64 = 200 * 1024 * 1024;

/// The bytes of an indexed file for the in-app viewer. Like `open_path` it only serves files WiseMann has
/// indexed, whatever the window asks for, and it is not an action: agents get a passage's location and text from
/// `document_view`, never a whole file.
#[tauri::command]
async fn document_bytes(
    daemon: State<'_, Arc<Daemon>>,
    path: String,
) -> Result<tauri::ipc::Response, AppError> {
    if !daemon.store().file_known(&path).await? {
        return Err(AppError::new(wm_types::ErrorCode::NotFound, "file"));
    }
    let size = std::fs::metadata(&path)
        .map_err(|_| AppError::new(wm_types::ErrorCode::NotFound, "file"))?
        .len();
    if size > VIEWER_MAX_BYTES {
        return Err(AppError::new(
            wm_types::ErrorCode::InvalidInput,
            "file too large",
        ));
    }
    let bytes = std::fs::read(&path)
        .map_err(|e| AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// The whole text of the file a cited passage came from (not PDFs: those are drawn from their bytes), with the
/// passage's place in it. Only for an indexed passage; not an action, for the same reason as `document_bytes`.
#[tauri::command]
async fn document_text(
    daemon: State<'_, Arc<Daemon>>,
    passage: String,
) -> Result<wm_types::DocumentText, AppError> {
    daemon.document_text(&passage).await
}

/// Show the licence files that ship inside the app (WiseMann's own, NOTICE, and every shipped crate's notice)
/// in Finder. Only that folder, never a path the window picks.
#[tauri::command]
fn open_licenses() -> Result<(), AppError> {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(|c| c.join("Resources")))
        .filter(|d| d.join("NOTICE").exists())
        .ok_or_else(|| {
            AppError::new(
                wm_types::ErrorCode::NotFound,
                "licences (a development build has none)",
            )
        })?;
    std::process::Command::new("open")
        .arg("--")
        .arg(&dir)
        .spawn()
        .map_err(|e| AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
    Ok(())
}

/// Where "Send feedback" in About goes. A fixed address: the window never picks one, and the app itself makes no
/// request (the user's browser opens the page).
const FEEDBACK_URL: &str = "https://github.com/craft-mann/wisemann/issues";

/// Open the project's issue tracker in the default browser.
#[tauri::command]
fn open_feedback() -> Result<(), AppError> {
    std::process::Command::new("open")
        .arg("--")
        .arg(FEEDBACK_URL)
        .spawn()
        .map_err(|e| AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
    Ok(())
}

/// Where "See what's new" in the update notice goes: the project's newest release page. A fixed address; the
/// window never picks one, and the app itself makes no request (the user's browser opens the page).
const RELEASES_PAGE: &str = "https://github.com/craft-mann/wisemann/releases/latest";

/// Open the newest release page in the default browser.
#[tauri::command]
fn open_release() -> Result<(), AppError> {
    std::process::Command::new("open")
        .arg("--")
        .arg(RELEASES_PAGE)
        .spawn()
        .map_err(|e| AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
    Ok(())
}

/// Ask where to save and write a text file (the Markdown export). Returns the chosen path, or nothing when
/// the user cancels.
#[tauri::command]
async fn save_text_file(
    app: tauri::AppHandle,
    name: String,
    content: String,
) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("Markdown", &["md"])
            .set_file_name(name)
            .blocking_save_file()
    })
    .await
    .map_err(|e| AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
    let Some(path) = chosen.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    std::fs::write(&path, content)
        .map_err(|e| AppError::new(wm_types::ErrorCode::Internal, e.to_string()))?;
    Ok(Some(path.to_string_lossy().into_owned()))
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
    let started = std::time::Instant::now();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(move |app| {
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
            tauri::Manager::manage(app, Asking::default());
            let settings =
                wm_core::Backend::settings_now(&**tauri::Manager::state::<Arc<Daemon>>(app));
            system::apply(app.handle(), &settings);
            // NFR-PERF-01: models load lazily, so this is the time to an interactive app.
            eprintln!("wisemann: ready in {} ms", started.elapsed().as_millis());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            action,
            pick_paths,
            ask_stream,
            ask_cancel,
            hide_quick,
            save_text_file,
            open_path,
            document_bytes,
            document_text,
            open_licenses,
            open_feedback,
            open_release,
            open_main,
            apply_system_settings
        ])
        .build(tauri::generate_context!())
        .expect("error while building WiseMann");
    app.run(|app, event| match event {
        // Closing the main window: with the menu-bar icon on, WiseMann keeps running there (the quick-ask
        // shortcut stays available); with it off, closing the window quits.
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::CloseRequested { api, .. },
            ..
        } if label == "main" => {
            let keep = tauri::Manager::try_state::<Arc<Daemon>>(app)
                .is_some_and(|d| wm_core::Backend::settings_now(&**d).menu_bar);
            if keep {
                api.prevent_close();
                if let Some(w) = tauri::Manager::get_webview_window(app, "main") {
                    let _ = w.hide();
                }
            } else {
                app.exit(0);
            }
        }
        // A click on the Dock icon brings the window back.
        tauri::RunEvent::Reopen { .. } => system::open_main(app, None, None, None),
        // Quitting while a model is loaded makes the Metal backend abort during process exit ("WiseMann quit
        // unexpectedly"). So as the app begins to quit: stop any answer being written, then unload the models
        // once background work has let go of them. Both quit events call this; it is safe to repeat.
        tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit => {
            if let Some(asking) = tauri::Manager::try_state::<Asking>(app) {
                for flag in asking.0.lock().unwrap_or_else(|e| e.into_inner()).values() {
                    flag.store(true, Ordering::SeqCst);
                }
            }
            if let Some(daemon) = tauri::Manager::try_state::<Arc<Daemon>>(app) {
                tauri::async_runtime::block_on(daemon.unload_models());
            }
        }
        _ => {}
    });
}
