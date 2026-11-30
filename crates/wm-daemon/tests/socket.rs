//! FR-AGT-04: off by default; on after the switch; changes apply without restart.

use serde_json::Value;
use wm_daemon::Daemon;
use wm_ipc::Client;
use wm_types::ErrorCode;

#[tokio::test]
async fn agent_access_gate() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("run/wm.sock");
    let daemon = Daemon::new(dir.path());
    let listener = wm_ipc::bind(&sock).await.unwrap();
    tokio::spawn(wm_ipc::serve(listener, daemon));

    let mut c = Client::connect(&sock, "test").await.unwrap();
    let err = c.call("agent_status", Value::Null).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::AgentAccessOff);

    std::fs::write(
        dir.path().join("settings.json"),
        r#"{"agent_access": true}"#,
    )
    .unwrap();
    let st = c.call("agent_status", Value::Null).await.unwrap();
    assert_eq!(st["agent_access"], true);
    let info = c.call("system_info", Value::Null).await.unwrap();
    assert!(info["memory_bytes"].as_u64().unwrap() > 0);

    let err = c.call("no_such_action", Value::Null).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::UnknownAction);
}
