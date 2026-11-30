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
    assert_eq!(tools.len(), ACTIONS.len());
    for a in ACTIONS {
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

#[tokio::test]
async fn tool_call_goes_through_the_real_socket() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("run/wm.sock");
    std::fs::write(
        dir.path().join("settings.json"),
        r#"{"agent_access": true}"#,
    )
    .unwrap();
    let listener = wm_ipc::bind(&sock).await.unwrap();
    tokio::spawn(wm_ipc::serve(listener, wm_daemon::Daemon::new(dir.path())));

    let s = Strings::new(Locale::En);
    let msg = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "system_info" } });
    let r = wm_mcp::handle(msg, &s, |name, args| {
        let sock = sock.clone();
        async move {
            wm_ipc::Client::connect(&sock, "mcp-test")
                .await?
                .call(&name, args)
                .await
        }
    })
    .await
    .unwrap();
    assert_eq!(r["result"]["isError"], false);
    assert!(
        r["result"]["structuredContent"]["memory_bytes"]
            .as_u64()
            .unwrap()
            > 0
    );
}

#[tokio::test]
async fn access_off_is_a_tool_error_not_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("run/wm.sock");
    let listener = wm_ipc::bind(&sock).await.unwrap();
    tokio::spawn(wm_ipc::serve(listener, wm_daemon::Daemon::new(dir.path())));
    let s = Strings::new(Locale::En);
    let msg = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "agent_status" } });
    let r = wm_mcp::handle(msg, &s, |name, args| {
        let sock = sock.clone();
        async move {
            wm_ipc::Client::connect(&sock, "mcp-test")
                .await?
                .call(&name, args)
                .await
        }
    })
    .await
    .unwrap();
    assert_eq!(r["result"]["isError"], true);
    assert_eq!(r["result"]["structuredContent"]["code"], "AGENT_ACCESS_OFF");
}
