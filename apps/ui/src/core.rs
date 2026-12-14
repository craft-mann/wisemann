//! The UI's only way to reach the core: the generic `action` Tauri command, which runs any `wm-core`
//! action as the desktop (the user at the keyboard). In a plain browser (development, screenshots)
//! there is no core, so callers fall back to local state.

use serde_json::{json, Value};
use wasm_bindgen::prelude::*;
use wm_types::{AppError, AppResult, ErrorCode};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn tauri_listen(
        event: &str,
        handler: &Closure<dyn FnMut(JsValue)>,
    ) -> Result<JsValue, JsValue>;
}

/// True inside the Tauri app.
pub fn available() -> bool {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &JsValue::from_str("__TAURI__")).ok())
        .is_some_and(|v| !v.is_undefined() && !v.is_null())
}

fn to_js(v: &Value) -> JsValue {
    js_sys::JSON::parse(&v.to_string()).unwrap_or(JsValue::NULL)
}

fn from_js(v: JsValue) -> Value {
    js_sys::JSON::stringify(&v)
        .ok()
        .and_then(|s| s.as_string())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

/// Run a core action. Errors keep their `ErrorCode` so the UI can show the right Fluent message.
pub async fn action(name: &str, params: Value) -> AppResult<Value> {
    if !available() {
        return Err(AppError::new(
            ErrorCode::Internal,
            "no core in this browser",
        ));
    }
    match tauri_invoke("action", to_js(&json!({ "name": name, "params": params }))).await {
        Ok(v) => Ok(from_js(v)),
        Err(e) => Err(serde_json::from_value(from_js(e))
            .unwrap_or_else(|_| AppError::new(ErrorCode::Internal, "core call failed"))),
    }
}

/// Ask the system file picker for a folder or files. Empty when cancelled or outside the app.
pub async fn pick_paths(folder: bool) -> Vec<String> {
    if !available() {
        return vec![];
    }
    match tauri_invoke("pick_paths", to_js(&json!({ "folder": folder }))).await {
        Ok(v) => serde_json::from_value(from_js(v)).unwrap_or_default(),
        Err(_) => vec![],
    }
}

/// True while the screen that made it is still shown. A task that outlives its screen must not touch that
/// screen's signals or callbacks (they are disposed with it, and using one panics): it checks `ok()` after
/// every `await`.
#[derive(Clone)]
pub struct Alive(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Alive {
    /// Call while building the screen: it turns false when the screen is removed.
    pub fn new() -> Self {
        use std::sync::atomic::{AtomicBool, Ordering};
        let on = std::sync::Arc::new(AtomicBool::new(true));
        let off = on.clone();
        leptos::prelude::on_cleanup(move || off.store(false, Ordering::Relaxed));
        Self(on)
    }

    pub fn ok(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// `Alive` plus "newest request wins": for a screen that loads again and again (a search box, a viewer that
/// switches files). `start()` before the request, `current(n)` after every `await`: false when the screen is
/// gone or a newer request was started, so an old answer never overwrites a newer one.
#[derive(Clone)]
pub struct Latest {
    alive: Alive,
    seq: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl Latest {
    /// Call while building the screen.
    pub fn new() -> Self {
        Self {
            alive: Alive::new(),
            seq: Default::default(),
        }
    }

    /// A new request begins: every earlier one stops counting.
    pub fn start(&self) -> u64 {
        self.seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
    }

    /// Cancel every request in flight without starting one (the screen's content was closed).
    pub fn cancel(&self) {
        self.start();
    }

    pub fn current(&self, n: u64) -> bool {
        self.alive.ok() && self.seq.load(std::sync::atomic::Ordering::Relaxed) == n
    }
}

/// Wait `ms` milliseconds.
pub async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(w) = web_sys::window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// Progress of answers being made: `(request, kind, data)` where kind is `piece` (new draft text) or
/// `phase` (`verifying`). The listener stays registered for the life of the page; callers ignore events
/// that are not theirs.
pub fn listen_ask_progress(mut handler: impl FnMut(String, String, String) + 'static) {
    if !available() {
        return;
    }
    let cb = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
        let payload =
            js_sys::Reflect::get(&event, &JsValue::from_str("payload")).unwrap_or(JsValue::NULL);
        let v = from_js(payload);
        let field = |k: &str| {
            v.get(k)
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_owned()
        };
        handler(field("request"), field("kind"), field("data"));
    });
    wasm_bindgen_futures::spawn_local(async move {
        let _ = tauri_listen("ask-progress", &cb).await;
        cb.forget();
    });
}

/// `ask` with the draft streamed as `ask-progress` events; resolves with the finished answer.
pub async fn ask_stream(
    request: &str,
    collection: &str,
    question: &str,
    thread: Option<&str>,
    filter: Option<Value>,
) -> AppResult<Value> {
    let args = json!({ "request": request, "collection": collection, "question": question, "thread": thread, "filter": filter });
    match tauri_invoke("ask_stream", to_js(&args)).await {
        Ok(v) => Ok(from_js(v)),
        Err(e) => Err(serde_json::from_value(from_js(e))
            .unwrap_or_else(|_| AppError::new(ErrorCode::Internal, "core call failed"))),
    }
}

/// Stop the answer being made for `request`.
pub async fn ask_cancel(request: &str) {
    if !available() {
        return;
    }
    let _ = tauri_invoke("ask_cancel", to_js(&json!({ "request": request }))).await;
}

/// Run one of the desktop shell's own commands (window and system helpers, not core actions).
pub async fn command(name: &str, args: Value) -> AppResult<Value> {
    if !available() {
        return Err(AppError::new(
            ErrorCode::Internal,
            "no shell in this browser",
        ));
    }
    match tauri_invoke(name, to_js(&args)).await {
        Ok(v) => Ok(from_js(v)),
        Err(e) => Err(serde_json::from_value(from_js(e))
            .unwrap_or_else(|_| AppError::new(ErrorCode::Internal, "shell call failed"))),
    }
}

/// Listen to an event the shell emits (`navigate`, ...). The handler gets the event's payload. It stays
/// registered for the life of the page.
pub fn listen_event(name: &'static str, mut handler: impl FnMut(Value) + 'static) {
    if !available() {
        return;
    }
    let cb = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
        let payload =
            js_sys::Reflect::get(&event, &JsValue::from_str("payload")).unwrap_or(JsValue::NULL);
        handler(from_js(payload));
    });
    wasm_bindgen_futures::spawn_local(async move {
        let _ = tauri_listen(name, &cb).await;
        cb.forget();
    });
}

/// Move keyboard focus to the element with this id, if it exists.
pub fn focus_element(id: &str) {
    use wasm_bindgen::JsCast;
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = el.focus();
    }
}

/// Scroll the element with this id into view, if it exists.
pub fn scroll_into_view(id: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
    {
        el.scroll_into_view();
    }
}

/// Scroll the element with this id to the top of its scrolling parent, if it exists.
pub fn scroll_to_top_of(id: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
    {
        el.scroll_into_view_with_bool(true);
    }
}

/// Save Markdown (or any text) to a file the user picks, or copy it to the clipboard when there is no shell
/// (a plain browser). Returns whether something was saved or copied.
pub async fn save_text(name: &str, content: &str) -> bool {
    if available() {
        return matches!(
            command("save_text_file", json!({ "name": name, "content": content })).await,
            Ok(v) if !v.is_null()
        );
    }
    match web_sys::window() {
        Some(w) => {
            wasm_bindgen_futures::JsFuture::from(w.navigator().clipboard().write_text(content))
                .await
                .is_ok()
        }
        None => false,
    }
}

/// The bytes of an indexed file for the in-app viewer (the app-only `document_bytes` command; agents cannot call it).
pub async fn document_bytes(path: &str) -> AppResult<js_sys::Uint8Array> {
    if !available() {
        return Err(AppError::new(
            ErrorCode::Internal,
            "no core in this browser",
        ));
    }
    match tauri_invoke("document_bytes", to_js(&json!({ "path": path }))).await {
        Ok(v) => Ok(js_sys::Uint8Array::new(&v)),
        Err(e) => Err(serde_json::from_value(from_js(e))
            .unwrap_or_else(|_| AppError::new(ErrorCode::Internal, "core call failed"))),
    }
}

/// The whole text of the file a passage came from, with the passage's place in it (non-PDF viewer).
pub async fn document_text(passage: &str) -> AppResult<wm_types::DocumentText> {
    if !available() {
        return Err(AppError::new(
            ErrorCode::Internal,
            "no core in this browser",
        ));
    }
    match tauri_invoke("document_text", to_js(&json!({ "passage": passage }))).await {
        Ok(v) => serde_json::from_value(from_js(v))
            .map_err(|_| AppError::new(ErrorCode::Internal, "bad reply")),
        Err(e) => Err(serde_json::from_value(from_js(e))
            .unwrap_or_else(|_| AppError::new(ErrorCode::Internal, "core call failed"))),
    }
}
