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
