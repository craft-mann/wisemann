//! Spec 04 end to end, through the real socket: FR-AGT-04 (off by default), FR-AGT-05 (tiers and
//! overrides), FR-AGT-06 (client approval), FR-AGT-07 (confirmation), FR-AGT-08 (activity log).

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use wm_daemon::{Daemon, Options};
use wm_ipc::Client;
use wm_types::{ErrorCode, Origin};

struct Rig {
    _dir: tempfile::TempDir,
    daemon: Arc<Daemon>,
    sock: std::path::PathBuf,
}

async fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("run/wm.sock");
    let opts = Options {
        confirm_timeout: Duration::from_millis(400),
        dev_auto_approve: false,
        ..Options::default()
    };
    let daemon = Daemon::open_with(dir.path(), opts).await.unwrap();
    let listener = wm_ipc::bind(&sock).await.unwrap();
    tokio::spawn(wm_ipc::serve(listener, daemon.clone()));
    Rig {
        _dir: dir,
        daemon,
        sock,
    }
}

impl Rig {
    /// A call as the desktop app (the user at the keyboard).
    async fn app(&self, name: &str, params: Value) -> Result<Value, wm_types::AppError> {
        wm_core::call(&*self.daemon, &Origin::Desktop, name, params).await
    }
    async fn agent(&self) -> Client {
        Client::connect(&self.sock, "test-agent").await.unwrap()
    }
    async fn turn_on(&self) {
        self.app("settings_set", json!({"agent_access": true}))
            .await
            .unwrap();
    }
    async fn approve_the_agent(&self, allow_read: bool) {
        let mut c = self.agent().await;
        let _ = c.call("agent_status", Value::Null).await; // first contact registers it, unapproved
        let list = self.app("agent_client_list", Value::Null).await.unwrap();
        let id = list[0]["id"].as_str().unwrap().to_owned();
        self.app(
            "agent_client_approve",
            json!({"id": id, "allow_read": allow_read}),
        )
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn off_by_default_then_client_approval_then_free_actions() {
    let r = rig().await;
    let mut c = r.agent().await;
    assert_eq!(
        c.call("agent_status", Value::Null).await.unwrap_err().code,
        ErrorCode::AgentAccessOff
    );

    r.turn_on().await; // takes effect on the next call, no restart
    assert_eq!(
        c.call("agent_status", Value::Null).await.unwrap_err().code,
        ErrorCode::ClientNotApproved
    );
    let pending = r.app("agent_client_list", Value::Null).await.unwrap();
    assert_eq!(pending[0]["approved"], false);
    assert_eq!(pending[0]["name"], "test-agent");

    r.approve_the_agent(false).await;
    assert_eq!(
        c.call("agent_status", Value::Null).await.unwrap()["agent_access"],
        true
    );
    assert!(
        c.call("system_info", Value::Null).await.unwrap()["memory_bytes"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert_eq!(
        c.call("no_such_action", Value::Null)
            .await
            .unwrap_err()
            .code,
        ErrorCode::UnknownAction
    );

    // Removing the client revokes it on the very next call.
    let id = r.app("agent_client_list", Value::Null).await.unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    r.app("agent_client_remove", json!({"id": id}))
        .await
        .unwrap();
    assert_eq!(
        c.call("agent_status", Value::Null).await.unwrap_err().code,
        ErrorCode::ClientNotApproved
    );
}

#[tokio::test]
async fn app_only_actions_are_blocked_for_agents() {
    let r = rig().await;
    r.turn_on().await;
    r.approve_the_agent(true).await;
    let mut c = r.agent().await;
    for name in [
        "agent_client_approve",
        "agent_client_remove",
        "agent_activity_clear",
        "confirmation_list",
        "confirmation_answer",
    ] {
        let e = c
            .call(name, json!({"id": "x", "allow": true}))
            .await
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::PermissionDenied, "{name}");
    }
}

#[tokio::test]
async fn confirm_tier_waits_for_the_user_and_times_out_as_no() {
    let r = rig().await;
    r.turn_on().await;
    r.approve_the_agent(false).await;
    let mut c = r.agent().await;

    // The user allows it.
    let call =
        tokio::spawn(async move { (c.call("settings_set", json!({"theme": "dark"})).await, c) });
    let id = loop {
        let list = r.app("confirmation_list", Value::Null).await.unwrap();
        if let Some(first) = list.as_array().and_then(|a| a.first()) {
            assert_eq!(first["action"], "settings_set");
            assert_eq!(
                first["params"],
                json!({"theme": "dark"}),
                "the dialog shows exactly what will run"
            );
            break first["id"].as_str().unwrap().to_owned();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    r.app("confirmation_answer", json!({"id": id, "allow": true}))
        .await
        .unwrap();
    let (res, mut c) = call.await.unwrap();
    assert_eq!(res.unwrap()["theme"], "dark");

    // The user denies it.
    let call =
        tokio::spawn(async move { (c.call("settings_set", json!({"theme": "light"})).await, c) });
    let id = loop {
        let list = r.app("confirmation_list", Value::Null).await.unwrap();
        if let Some(first) = list.as_array().and_then(|a| a.first()) {
            break first["id"].as_str().unwrap().to_owned();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    r.app("confirmation_answer", json!({"id": id, "allow": false}))
        .await
        .unwrap();
    let (res, mut c) = call.await.unwrap();
    assert_eq!(res.unwrap_err().code, ErrorCode::ConfirmationDenied);

    // Nobody answers: it is a no after the timeout.
    assert_eq!(
        c.call("settings_set", json!({"theme": "light"}))
            .await
            .unwrap_err()
            .code,
        ErrorCode::ConfirmationDenied
    );
    assert_eq!(
        r.app("settings_get", Value::Null).await.unwrap()["theme"],
        "dark",
        "denied calls change nothing"
    );
}

#[tokio::test]
async fn an_agent_cannot_widen_its_own_access_even_when_the_user_confirms() {
    let r = rig().await;
    r.turn_on().await;
    r.approve_the_agent(false).await;
    let mut c = r.agent().await;
    let call = tokio::spawn(async move {
        c.call(
            "settings_set",
            json!({"tool_policy": {"settings_set": "allow"}}),
        )
        .await
    });
    let id = loop {
        if let Some(f) = r
            .app("confirmation_list", Value::Null)
            .await
            .unwrap()
            .as_array()
            .and_then(|a| a.first())
        {
            break f["id"].as_str().unwrap().to_owned();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    r.app("confirmation_answer", json!({"id": id, "allow": true}))
        .await
        .unwrap();
    assert_eq!(
        call.await.unwrap().unwrap_err().code,
        ErrorCode::PermissionDenied
    );
    assert!(
        r.app("settings_get", Value::Null).await.unwrap()["tool_policy"]
            .as_object()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn user_overrides_change_what_agents_may_do() {
    let r = rig().await;
    r.turn_on().await;
    r.approve_the_agent(false).await;
    let mut c = r.agent().await;
    r.app(
        "settings_set",
        json!({"tool_policy": {"system_info": "block", "settings_set": "allow"}}),
    )
    .await
    .unwrap();
    assert_eq!(
        c.call("system_info", Value::Null).await.unwrap_err().code,
        ErrorCode::PermissionDenied
    );
    assert_eq!(
        c.call("settings_set", json!({"locale": "vi"}))
            .await
            .unwrap()["locale"],
        "vi",
        "Allow skips the dialog"
    );
}

#[tokio::test]
async fn activity_log_has_codes_only() {
    let r = rig().await;
    let mut c = r.agent().await;
    let _ = c.call("agent_status", Value::Null).await; // AGENT_ACCESS_OFF
    r.turn_on().await;
    r.approve_the_agent(false).await;
    c.call("settings_get", Value::Null).await.unwrap();
    let log = r
        .app("agent_activity_list", json!({"limit": 20}))
        .await
        .unwrap();
    let log = log.as_array().unwrap();
    assert_eq!(log[0]["action"], "settings_get");
    assert_eq!(log[0]["result"], "OK");
    assert!(log.iter().any(|e| e["result"] == "AGENT_ACCESS_OFF"));
    let text = log.iter().map(|e| e.to_string()).collect::<String>();
    assert!(
        !text.contains("params"),
        "FR-AGT-08: no arguments, questions or text in the log"
    );
    r.app("agent_activity_clear", Value::Null).await.unwrap();
    assert!(r
        .app("agent_activity_list", Value::Null)
        .await
        .unwrap()
        .as_array()
        .unwrap()
        .is_empty());
}
