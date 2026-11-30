//! The one action layer (spec 04). Every user-facing action is defined here once and is reachable
//! from the UI, the CLI and MCP. The registry is the single source for all three.

use serde_json::{json, Value};
use wm_types::{AppError, AppResult, ErrorCode, Tier};

/// One action. `cli` is the command path under `wisemann`; `description_key` is a Fluent key
/// present in both locales; `input_schema` is the JSON schema of its parameters.
#[derive(Debug, Clone, Copy)]
pub struct ActionDef {
    pub name: &'static str,
    pub tier: Tier,
    pub description_key: &'static str,
    pub cli: &'static [&'static str],
    pub input_schema: fn() -> Value,
}

fn no_params() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}

/// The registry. Add new actions here and in [`dispatch`]; the parity test fails if the CLI,
/// the MCP server or the locales are missing a binding.
pub const ACTIONS: &[ActionDef] = &[
    ActionDef {
        name: "system_info",
        tier: Tier::Free,
        description_key: "action-system_info-desc",
        cli: &["system", "info"],
        input_schema: no_params,
    },
    ActionDef {
        name: "agent_status",
        tier: Tier::Free,
        description_key: "action-agent_status-desc",
        cli: &["status"],
        input_schema: no_params,
    },
];

pub fn find(name: &str) -> Option<&'static ActionDef> {
    ACTIONS.iter().find(|a| a.name == name)
}

/// What the daemon implements. One method per action keeps the compiler honest about parity.
#[async_trait::async_trait]
pub trait Backend: Send + Sync {
    async fn system_info(&self) -> AppResult<wm_types::SystemInfo>;
    async fn agent_status(&self) -> AppResult<wm_types::AgentStatus>;
}

fn to_value<T: serde::Serialize>(v: T) -> AppResult<Value> {
    serde_json::to_value(v).map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))
}

/// Run an action by name. Unknown names fail with `UNKNOWN_ACTION`.
pub async fn dispatch<B: Backend + ?Sized>(
    backend: &B,
    name: &str,
    _params: Value,
) -> AppResult<Value> {
    match name {
        "system_info" => to_value(backend.system_info().await?),
        "agent_status" => to_value(backend.agent_status().await?),
        other => Err(AppError::new(ErrorCode::UnknownAction, other)),
    }
}

/// Markdown reference of every action, generated from the registry (FR-AGT-11).
pub fn agent_reference(describe: impl Fn(&str) -> String) -> String {
    let mut out = String::from(
        "# WiseMann actions\n\n| Action | CLI | Tier | What it does |\n| --- | --- | --- | --- |\n",
    );
    for a in ACTIONS {
        out.push_str(&format!(
            "| `{}` | `wisemann {}` | {:?} | {} |\n",
            a.name,
            a.cli.join(" "),
            a.tier,
            describe(a.description_key)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_names_are_unique() {
        let mut names: Vec<_> = ACTIONS.iter().map(|a| a.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ACTIONS.len());
    }

    #[tokio::test]
    async fn unknown_action_is_rejected() {
        struct B;
        #[async_trait::async_trait]
        impl Backend for B {
            async fn system_info(&self) -> AppResult<wm_types::SystemInfo> {
                unreachable!()
            }
            async fn agent_status(&self) -> AppResult<wm_types::AgentStatus> {
                unreachable!()
            }
        }
        let err = dispatch(&B, "nope", Value::Null).await.unwrap_err();
        assert_eq!(err.code, ErrorCode::UnknownAction);
    }
}
