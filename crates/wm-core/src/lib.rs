//! The one action layer (spec 04). Every user-facing action is defined here once and is reachable
//! from the UI, the CLI and MCP. The registry is the single source for all three, and `call` is the
//! single place permissions are decided.

use serde::Deserialize;
use serde_json::{json, Value};
use wm_types::{
    ActivityEntry, AgentClient, AgentStatus, Answer, AppError, AppResult, AskFilter, CatalogModel,
    Collection, Comparison, Confirmation, DocumentView, ErrorCode, FileInfo, InstalledModel,
    Origin, Settings, Source, SystemInfo, Thread, ThreadSummary, Tier, ToolPolicy, UpdateStatus,
};

/// One action. `cli` is the command path under `wisemann` (empty for Blocked actions, which exist only in
/// the app); `description_key` is a Fluent key present in both locales; `input_schema` is the JSON schema
/// of its parameters.
#[derive(Debug, Clone, Copy)]
pub struct ActionDef {
    pub name: &'static str,
    pub tier: Tier,
    pub description_key: &'static str,
    pub cli: &'static [&'static str],
    pub input_schema: fn() -> Value,
}

impl ActionDef {
    /// Blocked actions are the one exception to CLI/MCP parity: they change the agent's own
    /// permissions, so only the app (the user at the keyboard) may call them.
    pub fn agent_visible(&self) -> bool {
        self.tier != Tier::Blocked
    }
}

fn no_params() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}
fn settings_patch() -> Value {
    json!({ "type": "object", "description": "Changed settings only, e.g. {\"theme\": \"dark\"}", "additionalProperties": true })
}
fn limit_param() -> Value {
    json!({ "type": "object", "properties": { "limit": { "type": "integer", "minimum": 1, "maximum": 500, "default": 50 } }, "additionalProperties": false })
}
fn compare_param() -> Value {
    json!({ "type": "object", "properties": { "message": { "type": "string", "description": "Id of an answer that cites at least two passages (from `thread_get`)" } }, "required": ["message"], "additionalProperties": false })
}
fn id_param() -> Value {
    json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"], "additionalProperties": false })
}
fn passage_param() -> Value {
    json!({ "type": "object", "properties": { "passage": { "type": "string", "description": "Id of a cited passage (from `thread_get`, `ask` or `search`)" } }, "required": ["passage"], "additionalProperties": false })
}
fn approve_param() -> Value {
    json!({ "type": "object", "properties": { "id": { "type": "string" }, "allow_read": { "type": "boolean" } }, "required": ["id"], "additionalProperties": false })
}
fn answer_param() -> Value {
    json!({ "type": "object", "properties": { "id": { "type": "string" }, "allow": { "type": "boolean" } }, "required": ["id", "allow"], "additionalProperties": false })
}

fn collection_ref() -> Value {
    json!({ "type": "object", "properties": { "collection": { "type": "string", "description": "Collection id or name" } }, "required": ["collection"], "additionalProperties": false })
}
fn collection_create_param() -> Value {
    json!({ "type": "object", "properties": { "name": { "type": "string", "minLength": 1 } }, "required": ["name"], "additionalProperties": false })
}
fn collection_strict_param() -> Value {
    json!({ "type": "object", "properties": { "collection": { "type": "string", "description": "Collection id or name" }, "strict": { "type": "boolean", "description": "true: answer only with citations; false: uncited sentences may stay (marked)" } }, "required": ["collection", "strict"], "additionalProperties": false })
}
fn collection_rename_param() -> Value {
    json!({ "type": "object", "properties": { "collection": { "type": "string" }, "name": { "type": "string", "minLength": 1 } }, "required": ["collection", "name"], "additionalProperties": false })
}
fn source_add_param() -> Value {
    json!({ "type": "object", "properties": {
        "collection": { "type": "string", "description": "Collection id or name" },
        "path": { "type": "string", "description": "Absolute path of a folder or a file" },
        "recursive": { "type": "boolean", "default": true }
    }, "required": ["collection", "path"], "additionalProperties": false })
}
fn file_list_param() -> Value {
    json!({ "type": "object", "properties": {
        "collection": { "type": "string" },
        "status": { "type": "string", "enum": ["queued", "indexing", "ok", "needs_ocr", "failed", "unsupported"] }
    }, "required": ["collection"], "additionalProperties": false })
}
fn model_ref() -> Value {
    json!({ "type": "object", "properties": { "model": { "type": "string", "description": "Catalog id, e.g. qwen3-8b-q4_k_m" } }, "required": ["model"], "additionalProperties": false })
}
fn ask_param() -> Value {
    json!({ "type": "object", "properties": {
        "collection": { "type": "string", "description": "Collection id or name" },
        "question": { "type": "string", "minLength": 1 },
        "thread": { "type": "string", "description": "Continue this thread (follow-up question)" },
        "model": { "type": "string", "description": "Answer model id; default is the best installed" },
        "types": { "type": "array", "items": { "type": "string" }, "description": "Only cite files of these types, e.g. [\"pdf\", \"docx\"]" },
        "after": { "type": "string", "description": "Only cite files last modified on or after this day, YYYY-MM-DD" },
        "before": { "type": "string", "description": "Only cite files last modified on or before this day, YYYY-MM-DD" }
    }, "required": ["collection", "question"], "additionalProperties": false })
}
fn thread_list_param() -> Value {
    json!({ "type": "object", "properties": {
        "collection": { "type": "string" },
        "query": { "type": "string", "description": "Search past questions and answers" },
        "limit": { "type": "integer", "minimum": 1, "maximum": 200, "default": 50 }
    }, "additionalProperties": false })
}
fn optional_collection() -> Value {
    json!({ "type": "object", "properties": { "collection": { "type": "string" } }, "additionalProperties": false })
}

const fn def(
    name: &'static str,
    tier: Tier,
    key: &'static str,
    cli: &'static [&'static str],
    schema: fn() -> Value,
) -> ActionDef {
    ActionDef {
        name,
        tier,
        description_key: key,
        cli,
        input_schema: schema,
    }
}

/// The registry. Add new actions here, to [`Backend`] and to [`dispatch`]; the parity tests fail if the CLI,
/// the MCP server or the locales are missing a binding.
pub const ACTIONS: &[ActionDef] = &[
    def(
        "system_info",
        Tier::Free,
        "action-system_info-desc",
        &["system", "info"],
        no_params,
    ),
    def(
        "agent_status",
        Tier::Free,
        "action-agent_status-desc",
        &["status"],
        no_params,
    ),
    def(
        "settings_get",
        Tier::Free,
        "action-settings_get-desc",
        &["settings", "get"],
        no_params,
    ),
    def(
        "update_status",
        Tier::Free,
        "action-update_status-desc",
        &["update"],
        no_params,
    ),
    def(
        "settings_set",
        Tier::Confirm,
        "action-settings_set-desc",
        &["settings", "set"],
        settings_patch,
    ),
    def(
        "agent_client_list",
        Tier::Free,
        "action-agent_client_list-desc",
        &["agent", "clients"],
        no_params,
    ),
    def(
        "agent_activity_list",
        Tier::Free,
        "action-agent_activity_list-desc",
        &["agent", "activity"],
        limit_param,
    ),
    def(
        "collection_list",
        Tier::Free,
        "action-collection_list-desc",
        &["collection", "list"],
        no_params,
    ),
    def(
        "collection_create",
        Tier::Confirm,
        "action-collection_create-desc",
        &["collection", "create"],
        collection_create_param,
    ),
    def(
        "collection_rename",
        Tier::Confirm,
        "action-collection_rename-desc",
        &["collection", "rename"],
        collection_rename_param,
    ),
    def(
        "collection_strict",
        Tier::Confirm,
        "action-collection_strict-desc",
        &["collection", "strict"],
        collection_strict_param,
    ),
    def(
        "collection_delete",
        Tier::Confirm,
        "action-collection_delete-desc",
        &["collection", "delete"],
        collection_ref,
    ),
    def(
        "collection_reindex",
        Tier::Free,
        "action-collection_reindex-desc",
        &["collection", "reindex"],
        collection_ref,
    ),
    def(
        "collection_files",
        Tier::ReadContent,
        "action-collection_files-desc",
        &["collection", "files"],
        file_list_param,
    ),
    def(
        "source_list",
        Tier::ReadContent,
        "action-source_list-desc",
        &["source", "list"],
        optional_collection,
    ),
    def(
        "source_add",
        Tier::Confirm,
        "action-source_add-desc",
        &["source", "add"],
        source_add_param,
    ),
    def(
        "source_remove",
        Tier::Confirm,
        "action-source_remove-desc",
        &["source", "remove"],
        id_param,
    ),
    def(
        "catalog_list",
        Tier::Free,
        "action-catalog_list-desc",
        &["model", "catalog"],
        no_params,
    ),
    def(
        "model_list",
        Tier::Free,
        "action-model_list-desc",
        &["model", "list"],
        no_params,
    ),
    def(
        "model_download",
        Tier::Confirm,
        "action-model_download-desc",
        &["model", "download"],
        model_ref,
    ),
    def(
        "model_pause",
        Tier::Free,
        "action-model_pause-desc",
        &["model", "pause"],
        model_ref,
    ),
    def(
        "model_remove",
        Tier::Confirm,
        "action-model_remove-desc",
        &["model", "remove"],
        model_ref,
    ),
    def(
        "ask",
        Tier::ReadContent,
        "action-ask-desc",
        &["ask"],
        ask_param,
    ),
    def(
        "thread_list",
        Tier::ReadContent,
        "action-thread_list-desc",
        &["thread", "list"],
        thread_list_param,
    ),
    def(
        "compare",
        Tier::ReadContent,
        "action-compare-desc",
        &["compare"],
        compare_param,
    ),
    def(
        "document_view",
        Tier::ReadContent,
        "action-document_view-desc",
        &["document", "view"],
        passage_param,
    ),
    def(
        "thread_get",
        Tier::ReadContent,
        "action-thread_get-desc",
        &["thread", "show"],
        id_param,
    ),
    def(
        "thread_delete",
        Tier::Confirm,
        "action-thread_delete-desc",
        &["thread", "delete"],
        id_param,
    ),
    // App-only: they change who may talk to WiseMann, so an agent can never call them.
    def(
        "agent_client_approve",
        Tier::Blocked,
        "action-agent_client_approve-desc",
        &[],
        approve_param,
    ),
    def(
        "agent_client_remove",
        Tier::Blocked,
        "action-agent_client_remove-desc",
        &[],
        id_param,
    ),
    def(
        "agent_activity_clear",
        Tier::Blocked,
        "action-agent_activity_clear-desc",
        &[],
        no_params,
    ),
    def(
        "data_wipe",
        Tier::Blocked,
        "action-data_wipe-desc",
        &[],
        no_params,
    ),
    def(
        "confirmation_list",
        Tier::Blocked,
        "action-confirmation_list-desc",
        &[],
        no_params,
    ),
    def(
        "confirmation_answer",
        Tier::Blocked,
        "action-confirmation_answer-desc",
        &[],
        answer_param,
    ),
];

pub fn find(name: &str) -> Option<&'static ActionDef> {
    ACTIONS.iter().find(|a| a.name == name)
}

/// What the daemon implements: one method per action (so the compiler keeps the registry honest),
/// plus the few things `call` needs to decide permissions.
#[async_trait::async_trait]
pub trait Backend: Send + Sync {
    // Actions
    async fn system_info(&self) -> AppResult<SystemInfo>;
    async fn agent_status(&self) -> AppResult<AgentStatus>;
    async fn settings_get(&self) -> AppResult<Settings>;
    /// The newest release, if the user turned the check on (FR-SET-08). Asks GitHub at most once a day;
    /// with the setting off it answers from nothing and contacts no one.
    async fn update_status(&self) -> AppResult<UpdateStatus>;
    /// `from_app` is true only for the desktop: agents can't change `agent_access` or `tool_policy`.
    async fn settings_set(&self, patch: Value, from_app: bool) -> AppResult<Settings>;
    async fn agent_client_list(&self) -> AppResult<Vec<AgentClient>>;
    async fn agent_client_approve(&self, id: &str, allow_read: bool) -> AppResult<()>;
    async fn agent_client_remove(&self, id: &str) -> AppResult<()>;
    async fn agent_activity_list(&self, limit: u32) -> AppResult<Vec<ActivityEntry>>;
    async fn agent_activity_clear(&self) -> AppResult<()>;
    async fn confirmation_list(&self) -> AppResult<Vec<Confirmation>>;
    async fn confirmation_answer(&self, id: &str, allow: bool) -> AppResult<()>;

    async fn collection_list(&self) -> AppResult<Vec<Collection>>;
    async fn collection_create(&self, name: &str) -> AppResult<Collection>;
    async fn collection_rename(&self, collection: &str, name: &str) -> AppResult<()>;
    /// Turn "answer only with citations" on or off for one collection.
    async fn collection_strict(&self, collection: &str, strict: bool) -> AppResult<()>;
    async fn collection_delete(&self, collection: &str) -> AppResult<()>;
    async fn collection_reindex(&self, collection: &str) -> AppResult<()>;
    async fn collection_files(
        &self,
        collection: &str,
        status: Option<&str>,
    ) -> AppResult<Vec<FileInfo>>;
    async fn source_list(&self, collection: Option<&str>) -> AppResult<Vec<Source>>;
    async fn source_add(&self, collection: &str, path: &str, recursive: bool) -> AppResult<Source>;
    async fn source_remove(&self, id: &str) -> AppResult<()>;

    async fn catalog_list(&self) -> AppResult<Vec<CatalogModel>>;
    async fn model_list(&self) -> AppResult<Vec<InstalledModel>>;
    async fn model_download(&self, model: &str) -> AppResult<()>;
    async fn model_pause(&self, model: &str) -> AppResult<()>;
    async fn model_remove(&self, model: &str) -> AppResult<()>;

    async fn ask_filtered(
        &self,
        collection: &str,
        question: &str,
        thread: Option<&str>,
        model: Option<&str>,
        filter: &AskFilter,
    ) -> AppResult<Answer>;

    /// Ask without a filter: every file in the collection may be cited.
    async fn ask(
        &self,
        collection: &str,
        question: &str,
        thread: Option<&str>,
        model: Option<&str>,
    ) -> AppResult<Answer> {
        self.ask_filtered(collection, question, thread, model, &AskFilter::default())
            .await
    }
    async fn thread_list(
        &self,
        collection: Option<&str>,
        query: Option<&str>,
        limit: u32,
    ) -> AppResult<Vec<ThreadSummary>>;
    async fn thread_get(&self, id: &str) -> AppResult<Thread>;
    /// Where a cited passage sits in its file (page, section, text), for the viewer, the CLI and MCP.
    async fn document_view(&self, passage: &str) -> AppResult<DocumentView>;
    /// Put the passages an answer cited side by side with a summary and an aspect table, every cell checked
    /// against its passage (FR-CMP-01/02).
    async fn compare(&self, message: &str) -> AppResult<Comparison>;
    async fn thread_delete(&self, id: &str) -> AppResult<()>;
    /// App-only: delete every collection's index, every saved question and answer, and every vector. The
    /// user's documents and the downloaded models are never touched (FR-SET-04).
    async fn data_wipe(&self) -> AppResult<()>;

    // Permission support
    fn settings_now(&self) -> Settings;
    /// Find or register the client (new ones start unapproved).
    async fn client_for(&self, name: &str, pid: Option<i32>) -> AppResult<AgentClient>;
    /// Ask the user and wait (the daemon applies the 5-minute timeout). `false` means denied or timed out.
    async fn confirm(&self, client: &AgentClient, action: &ActionDef, params: &Value) -> bool;
    async fn log_activity(&self, client: &str, action: &str, result: &str);
}

#[derive(Debug, PartialEq, Eq)]
pub enum Gate {
    Run,
    /// Show an on-screen confirmation first.
    Confirm,
    Deny(ErrorCode),
}

/// The permission rule (spec 04, "Tiers"): the master switch and client approval come first, then the
/// user's per-action override, else the tier default. Pure, so it is easy to test exhaustively.
pub fn gate(def: &ActionDef, settings: &Settings, client: &AgentClient) -> Gate {
    if !settings.agent_access {
        return Gate::Deny(ErrorCode::AgentAccessOff);
    }
    if !client.approved {
        return Gate::Deny(ErrorCode::ClientNotApproved);
    }
    let policy = match def.tier {
        Tier::Blocked => ToolPolicy::Block, // nothing can lift this
        t => settings
            .tool_policy
            .get(def.name)
            .copied()
            .unwrap_or(match t {
                Tier::Confirm => ToolPolicy::Ask,
                _ => ToolPolicy::Allow,
            }),
    };
    match policy {
        ToolPolicy::Block => Gate::Deny(ErrorCode::PermissionDenied),
        ToolPolicy::Ask => Gate::Confirm,
        ToolPolicy::Allow if def.tier == Tier::ReadContent && !client.allow_read => {
            Gate::Deny(ErrorCode::PermissionDenied)
        }
        ToolPolicy::Allow => Gate::Run,
    }
}

/// The entry point for every action from every client. The desktop app (the user at the keyboard) runs
/// directly; socket clients go through the gate, and every socket call is logged by code (FR-AGT-08).
pub async fn call<B: Backend + ?Sized>(
    b: &B,
    origin: &Origin,
    name: &str,
    params: Value,
) -> AppResult<Value> {
    let Origin::Socket { client, pid } = origin else {
        return dispatch(b, true, name, params).await;
    };
    let outcome = call_from_socket(b, client, *pid, name, params).await;
    let code = match &outcome {
        Ok(_) => "OK".to_owned(),
        Err(e) => e.code.as_str(),
    };
    b.log_activity(client, name, &code).await;
    outcome
}

async fn call_from_socket<B: Backend + ?Sized>(
    b: &B,
    client: &str,
    pid: Option<i32>,
    name: &str,
    params: Value,
) -> AppResult<Value> {
    // The master switch is checked before anything else, so nothing leaks while access is off.
    if !b.settings_now().agent_access {
        return Err(AppError::new(
            ErrorCode::AgentAccessOff,
            "agent access is off",
        ));
    }
    let c = b.client_for(client, pid).await?;
    let Some(def) = find(name) else {
        return Err(AppError::new(ErrorCode::UnknownAction, name));
    };
    match gate(def, &b.settings_now(), &c) {
        Gate::Deny(code) => return Err(AppError::new(code, name)),
        Gate::Confirm => {
            if !b.confirm(&c, def, &params).await {
                return Err(AppError::new(ErrorCode::ConfirmationDenied, name));
            }
        }
        Gate::Run => {}
    }
    dispatch(b, false, name, params).await
}

#[derive(Deserialize)]
struct MessageParams {
    message: String,
}
#[derive(Deserialize)]
struct PassageParams {
    passage: String,
}
#[derive(Deserialize)]
struct IdParams {
    id: String,
}
#[derive(Deserialize)]
struct ApproveParams {
    id: String,
    #[serde(default)]
    allow_read: bool,
}
#[derive(Deserialize)]
struct AnswerParams {
    id: String,
    allow: bool,
}
#[derive(Deserialize)]
struct CollectionParams {
    collection: String,
}
#[derive(Deserialize)]
struct CreateParams {
    name: String,
}
#[derive(Deserialize)]
struct StrictParams {
    collection: String,
    strict: bool,
}
#[derive(Deserialize)]
struct RenameParams {
    collection: String,
    name: String,
}
#[derive(Deserialize)]
struct FilesParams {
    collection: String,
    status: Option<String>,
}
#[derive(Deserialize)]
struct ModelParams {
    model: String,
}
#[derive(Deserialize)]
struct AskParams {
    collection: String,
    question: String,
    thread: Option<String>,
    model: Option<String>,
    /// File extensions to cite from; empty means every type.
    #[serde(default)]
    types: Vec<String>,
    /// `YYYY-MM-DD`: only files last modified on or after this day.
    after: Option<String>,
    /// `YYYY-MM-DD`: only files last modified on or before this day.
    before: Option<String>,
}

impl AskParams {
    fn filter(&self) -> AppResult<AskFilter> {
        let day = |what: &str, v: &Option<String>| -> AppResult<Option<i64>> {
            v.as_deref()
                .map(|d| {
                    wm_types::parse_date(d).ok_or_else(|| {
                        AppError::new(
                            ErrorCode::InvalidInput,
                            format!("{what} must be a date like 2026-12-01"),
                        )
                    })
                })
                .transpose()
        };
        Ok(AskFilter {
            types: self.types.clone(),
            modified_after: day("after", &self.after)?,
            // "Before" includes the whole day.
            modified_before: day("before", &self.before)?.map(|t| t + 86_399),
        })
    }
}
#[derive(Deserialize, Default)]
struct ThreadListParams {
    collection: Option<String>,
    query: Option<String>,
    limit: Option<u32>,
}
#[derive(Deserialize, Default)]
struct OptCollectionParams {
    collection: Option<String>,
}
#[derive(Deserialize)]
struct SourceAddParams {
    collection: String,
    path: String,
    recursive: Option<bool>,
}
#[derive(Deserialize, Default)]
struct LimitParams {
    limit: Option<u32>,
}

fn parse<T: for<'de> Deserialize<'de>>(params: Value) -> AppResult<T> {
    serde_json::from_value(params)
        .map_err(|e| AppError::new(ErrorCode::InvalidInput, e.to_string()))
}

fn to_value<T: serde::Serialize>(v: T) -> AppResult<Value> {
    serde_json::to_value(v).map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))
}

/// Run an action with no permission checks: use [`call`] unless you have already decided.
pub async fn dispatch<B: Backend + ?Sized>(
    b: &B,
    from_app: bool,
    name: &str,
    params: Value,
) -> AppResult<Value> {
    let params = if params.is_null() { json!({}) } else { params };
    match name {
        "system_info" => to_value(b.system_info().await?),
        "agent_status" => to_value(b.agent_status().await?),
        "settings_get" => to_value(b.settings_get().await?),
        "update_status" => to_value(b.update_status().await?),
        "settings_set" => to_value(b.settings_set(params, from_app).await?),
        "agent_client_list" => to_value(b.agent_client_list().await?),
        "agent_activity_list" => {
            let p: LimitParams = parse(params)?;
            to_value(
                b.agent_activity_list(p.limit.unwrap_or(50).clamp(1, 500))
                    .await?,
            )
        }
        "collection_list" => to_value(b.collection_list().await?),
        "collection_create" => {
            let p: CreateParams = parse(params)?;
            to_value(b.collection_create(&p.name).await?)
        }
        "collection_rename" => {
            let p: RenameParams = parse(params)?;
            to_value(b.collection_rename(&p.collection, &p.name).await?)
        }
        "collection_strict" => {
            let p: StrictParams = parse(params)?;
            to_value(b.collection_strict(&p.collection, p.strict).await?)
        }
        "collection_delete" => {
            let p: CollectionParams = parse(params)?;
            to_value(b.collection_delete(&p.collection).await?)
        }
        "collection_reindex" => {
            let p: CollectionParams = parse(params)?;
            to_value(b.collection_reindex(&p.collection).await?)
        }
        "collection_files" => {
            let p: FilesParams = parse(params)?;
            to_value(
                b.collection_files(&p.collection, p.status.as_deref())
                    .await?,
            )
        }
        "source_list" => {
            let p: OptCollectionParams = parse(params)?;
            to_value(b.source_list(p.collection.as_deref()).await?)
        }
        "source_add" => {
            let p: SourceAddParams = parse(params)?;
            to_value(
                b.source_add(&p.collection, &p.path, p.recursive.unwrap_or(true))
                    .await?,
            )
        }
        "source_remove" => {
            let p: IdParams = parse(params)?;
            to_value(b.source_remove(&p.id).await?)
        }
        "catalog_list" => to_value(b.catalog_list().await?),
        "model_list" => to_value(b.model_list().await?),
        "model_download" => {
            let p: ModelParams = parse(params)?;
            to_value(b.model_download(&p.model).await?)
        }
        "model_pause" => {
            let p: ModelParams = parse(params)?;
            to_value(b.model_pause(&p.model).await?)
        }
        "model_remove" => {
            let p: ModelParams = parse(params)?;
            to_value(b.model_remove(&p.model).await?)
        }
        "ask" => {
            let p: AskParams = parse(params)?;
            let filter = p.filter()?;
            to_value(
                b.ask_filtered(
                    &p.collection,
                    &p.question,
                    p.thread.as_deref(),
                    p.model.as_deref(),
                    &filter,
                )
                .await?,
            )
        }
        "thread_list" => {
            let p: ThreadListParams = parse(params)?;
            to_value(
                b.thread_list(
                    p.collection.as_deref(),
                    p.query.as_deref(),
                    p.limit.unwrap_or(50).clamp(1, 200),
                )
                .await?,
            )
        }
        "compare" => {
            let p: MessageParams = parse(params)?;
            to_value(b.compare(&p.message).await?)
        }
        "thread_get" => {
            let p: IdParams = parse(params)?;
            to_value(b.thread_get(&p.id).await?)
        }
        "document_view" => {
            let p: PassageParams = parse(params)?;
            to_value(b.document_view(&p.passage).await?)
        }
        "data_wipe" => to_value(b.data_wipe().await?),
        "thread_delete" => {
            let p: IdParams = parse(params)?;
            to_value(b.thread_delete(&p.id).await?)
        }
        "agent_client_approve" => {
            let p: ApproveParams = parse(params)?;
            to_value(b.agent_client_approve(&p.id, p.allow_read).await?)
        }
        "agent_client_remove" => {
            let p: IdParams = parse(params)?;
            to_value(b.agent_client_remove(&p.id).await?)
        }
        "agent_activity_clear" => to_value(b.agent_activity_clear().await?),
        "confirmation_list" => to_value(b.confirmation_list().await?),
        "confirmation_answer" => {
            let p: AnswerParams = parse(params)?;
            to_value(b.confirmation_answer(&p.id, p.allow).await?)
        }
        other => Err(AppError::new(ErrorCode::UnknownAction, other)),
    }
}

/// Markdown reference of every agent-visible action, generated from the registry (FR-AGT-11).
pub fn agent_reference(describe: impl Fn(&str) -> String) -> String {
    let mut out = String::from(
        "# WiseMann actions\n\n| Action | CLI | Tier | What it does |\n| --- | --- | --- | --- |\n",
    );
    for a in ACTIONS.iter().filter(|a| a.agent_visible()) {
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

    fn client(approved: bool, allow_read: bool) -> AgentClient {
        AgentClient {
            id: "c".into(),
            name: "mcp".into(),
            path: "/p".into(),
            approved,
            allow_read,
            first_seen: 0,
            last_used: None,
        }
    }
    fn on() -> Settings {
        Settings {
            agent_access: true,
            ..Settings::default()
        }
    }
    fn d(name: &str) -> &'static ActionDef {
        find(name).unwrap()
    }

    #[test]
    fn action_names_are_unique_and_blocked_actions_have_no_cli_path() {
        let mut names: Vec<_> = ACTIONS.iter().map(|a| a.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ACTIONS.len());
        for a in ACTIONS {
            assert_eq!(
                a.cli.is_empty(),
                !a.agent_visible(),
                "{}: only Blocked actions are CLI-less",
                a.name
            );
        }
    }

    #[test]
    fn master_switch_and_approval_come_first() {
        assert_eq!(
            gate(d("system_info"), &Settings::default(), &client(true, true)),
            Gate::Deny(ErrorCode::AgentAccessOff)
        );
        assert_eq!(
            gate(d("system_info"), &on(), &client(false, false)),
            Gate::Deny(ErrorCode::ClientNotApproved)
        );
        assert_eq!(
            gate(d("system_info"), &on(), &client(true, false)),
            Gate::Run
        );
    }

    #[test]
    fn tier_defaults() {
        let c = client(true, false);
        assert_eq!(
            gate(d("settings_set"), &on(), &c),
            Gate::Confirm,
            "Confirm tier asks"
        );
        assert_eq!(
            gate(d("agent_client_approve"), &on(), &c),
            Gate::Deny(ErrorCode::PermissionDenied),
            "an agent can't approve itself"
        );
        assert_eq!(
            gate(d("confirmation_answer"), &on(), &client(true, true)),
            Gate::Deny(ErrorCode::PermissionDenied),
            "or answer its own prompt"
        );
    }

    #[test]
    fn user_overrides_apply_except_to_blocked_actions() {
        let mut s = on();
        s.tool_policy
            .insert("system_info".into(), ToolPolicy::Block);
        s.tool_policy
            .insert("settings_set".into(), ToolPolicy::Allow);
        s.tool_policy
            .insert("agent_client_approve".into(), ToolPolicy::Allow);
        let c = client(true, true);
        assert_eq!(
            gate(d("system_info"), &s, &c),
            Gate::Deny(ErrorCode::PermissionDenied)
        );
        assert_eq!(gate(d("settings_set"), &s, &c), Gate::Run);
        assert_eq!(
            gate(d("agent_client_approve"), &s, &c),
            Gate::Deny(ErrorCode::PermissionDenied),
            "Blocked can't be lifted"
        );
    }

    #[test]
    fn registry_descriptions_resolve_in_the_agent_reference() {
        let md = agent_reference(|k| k.to_owned());
        assert!(md.contains("wisemann settings set"));
        assert!(
            !md.contains("agent_client_approve"),
            "app-only actions are not advertised to agents"
        );
    }
}
