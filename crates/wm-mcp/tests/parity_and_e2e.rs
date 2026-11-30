use serde_json::{json, Value};
use wm_core::ACTIONS;
use wm_i18n::{Locale, Strings};

#[tokio::test]
async fn every_action_is_a_tool_with_a_description() {
    let s = Strings::new(Locale::En);
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let r = wm_mcp::handle(msg, &s, |_, _| async { Ok(Value::Null) })
        .await
        .unwrap();
    let tools = r["result"]["tools"].as_array().unwrap();
    let visible: Vec<_> = ACTIONS.iter().filter(|a| a.agent_visible()).collect();
    assert_eq!(tools.len(), visible.len(), "app-only actions are not tools");
    for a in visible {
        let t = tools
            .iter()
            .find(|t| t["name"] == a.name)
            .unwrap_or_else(|| panic!("no tool for {}", a.name));
        assert_ne!(
            t["description"], a.description_key,
            "description key unresolved"
        );
    }
}

async fn serve(approve: bool, access: bool) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("run/wm.sock");
    if access {
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"agent_access": true}"#,
        )
        .unwrap();
    }
    let opts = wm_daemon::Options {
        confirm_timeout: std::time::Duration::from_millis(200),
        dev_auto_approve: approve,
        ..wm_daemon::Options::default()
    };
    let daemon = wm_daemon::Daemon::open_with(dir.path(), opts)
        .await
        .unwrap();
    let listener = wm_ipc::bind(&sock).await.unwrap();
    tokio::spawn(wm_ipc::serve(listener, daemon));
    (dir, sock)
}

async fn call_tool(sock: &std::path::Path, name: &str, args: Value) -> Value {
    let s = Strings::new(Locale::En);
    let msg = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": name, "arguments": args } });
    wm_mcp::handle(msg, &s, |name, args| {
        let sock = sock.to_owned();
        async move {
            wm_ipc::Client::connect(&sock, "mcp-test")
                .await?
                .call(&name, args)
                .await
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn tool_call_goes_through_the_real_socket() {
    let (_d, sock) = serve(true, true).await;
    let r = call_tool(&sock, "system_info", json!({})).await;
    assert_eq!(r["result"]["isError"], false);
    assert!(
        r["result"]["structuredContent"]["memory_bytes"]
            .as_u64()
            .unwrap()
            > 0
    );
    let r = call_tool(&sock, "settings_get", json!({})).await;
    assert_eq!(r["result"]["structuredContent"]["agent_access"], true);
}

#[tokio::test]
async fn refusals_are_tool_errors_with_a_code_not_crashes() {
    let (_d, off) = serve(false, false).await;
    let r = call_tool(&off, "agent_status", json!({})).await;
    assert_eq!(r["result"]["isError"], true);
    assert_eq!(r["result"]["structuredContent"]["code"], "AGENT_ACCESS_OFF");

    let (_d, unapproved) = serve(false, true).await;
    let r = call_tool(&unapproved, "agent_status", json!({})).await;
    assert_eq!(
        r["result"]["structuredContent"]["code"],
        "CLIENT_NOT_APPROVED"
    );

    // A new client is refused before any confirmation is even asked.
    let (_d, no_ui) = serve(false, true).await;
    let _ = call_tool(&no_ui, "agent_status", json!({})).await; // registers the client
    let r = call_tool(&no_ui, "settings_set", json!({"theme": "dark"})).await;
    assert_eq!(
        r["result"]["structuredContent"]["code"],
        "CLIENT_NOT_APPROVED"
    );
}

#[tokio::test]
async fn app_only_actions_are_not_tools() {
    let s = Strings::new(Locale::En);
    let r = wm_mcp::handle(
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        &s,
        |_, _| async { Ok(Value::Null) },
    )
    .await
    .unwrap();
    let names: Vec<_> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect();
    assert!(!names
        .iter()
        .any(|n| n == "agent_client_approve" || n == "confirmation_answer"));
    let (_d, sock) = serve(true, true).await;
    let r = wm_mcp::handle(
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "agent_client_approve", "arguments": {"id": "x"} } }),
        &s,
        |name, args| { let sock = sock.clone(); async move { wm_ipc::Client::connect(&sock, "m").await?.call(&name, args).await } },
    )
    .await
    .unwrap();
    assert_eq!(
        r["error"]["code"], -32602,
        "an unknown tool, not a permission error: agents can't even see it"
    );
}
