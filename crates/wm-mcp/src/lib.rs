//! Minimal MCP server over stdio (protocol 2025-06-18): `initialize`, `tools/list`, `tools/call`.
//! Every registry action is a tool; calls go to the daemon over the local socket. Hand-rolled for M0
//! (two tools); revisit `rmcp` when resources and streaming arrive.

use serde_json::{json, Value};
use wm_core::ACTIONS;
use wm_i18n::Strings;
use wm_types::{AppError, Tier};

pub const PROTOCOL: &str = "2025-06-18";

pub fn tools(strings: &Strings) -> Value {
    let list: Vec<Value> = ACTIONS
        .iter()
        .filter(|a| a.agent_visible())
        .map(|a| {
            json!({
                "name": a.name,
                "description": strings.get(a.description_key),
                "inputSchema": (a.input_schema)(),
                "annotations": { "readOnlyHint": matches!(a.tier, Tier::Free | Tier::ReadContent) }
            })
        })
        .collect();
    json!({ "tools": list })
}

pub fn tool_result(r: Result<Value, AppError>) -> Value {
    match r {
        Ok(v) => json!({
            "content": [{ "type": "text", "text": serde_json::to_string(&v).unwrap_or_default() }],
            "structuredContent": v,
            "isError": false
        }),
        Err(e) => json!({
            "content": [{ "type": "text", "text": format!("{}: {}", e.code.as_str(), e.detail) }],
            "structuredContent": { "code": e.code.as_str() },
            "isError": true
        }),
    }
}

/// Handle one JSON-RPC message. `call` runs an action (the binary forwards to the daemon).
/// Returns `None` for notifications.
pub async fn handle<F, Fut>(msg: Value, strings: &Strings, call: F) -> Option<Value>
where
    F: Fn(String, Value) -> Fut,
    Fut: std::future::Future<Output = Result<Value, AppError>>,
{
    let id = msg.get("id").cloned()?;
    let method = msg
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let result = match method {
        "initialize" => json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "wisemann", "version": env!("CARGO_PKG_VERSION") }
        }),
        "ping" => json!({}),
        "tools/list" => tools(strings),
        "tools/call" => {
            let p = msg.get("params").cloned().unwrap_or(Value::Null);
            let name = p
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if !wm_core::find(&name).is_some_and(|a| a.agent_visible()) {
                return Some(
                    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32602, "message": format!("unknown tool: {name}") } }),
                );
            }
            tool_result(call(name, p.get("arguments").cloned().unwrap_or(Value::Null)).await)
        }
        other => {
            return Some(
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("method not found: {other}") } }),
            )
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}
