//! `wisemann` command tree. Each leaf maps to a registry action (spec 04); the parity test checks
//! that every registry action has a command here.

use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "wisemann",
    version,
    about = "Ask your documents from the command line. Everything stays on this Mac."
)]
pub struct Cli {
    /// Print the raw JSON result.
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Show whether WiseMann is running and may be used by other apps.
    Status,
    /// Is a newer version out? (Only when "Check for updates" is on; nothing is downloaded.)
    Update,
    /// This Mac.
    System {
        #[command(subcommand)]
        what: SystemCmd,
    },
    /// Settings.
    Settings {
        #[command(subcommand)]
        what: SettingsCmd,
    },
    /// Collections of documents you can ask about.
    Collection {
        #[command(subcommand)]
        what: CollectionCmd,
    },
    /// Folders and files added to collections.
    Source {
        #[command(subcommand)]
        what: SourceCmd,
    },
    /// Compare the passages an answer cited side by side (needs an answer that cites two or more).
    Compare {
        /// Id of the answer message (see `thread show`).
        message: String,
    },
    /// Ask a question about a collection. The answer cites its sources, or says it found nothing.
    Ask {
        /// Collection id or name.
        collection: String,
        question: String,
        /// Continue an earlier thread (a follow-up question).
        #[arg(long)]
        thread: Option<String>,
        /// Answer model id (default: the largest installed).
        #[arg(long)]
        model: Option<String>,
        /// Only cite files of this type (repeatable), e.g. `--type pdf --type docx`.
        #[arg(long = "type")]
        types: Vec<String>,
        /// Only cite files modified on or after this day (YYYY-MM-DD).
        #[arg(long)]
        after: Option<String>,
        /// Only cite files modified on or before this day (YYYY-MM-DD).
        #[arg(long)]
        before: Option<String>,
    },
    /// Past questions and answers.
    Thread {
        #[command(subcommand)]
        what: ThreadCmd,
    },
    /// Where a cited passage is in its file.
    Document {
        #[command(subcommand)]
        what: DocumentCmd,
    },
    /// Models on this Mac.
    Model {
        #[command(subcommand)]
        what: ModelCmd,
    },
    /// Other apps and scripts that use WiseMann.
    Agent {
        #[command(subcommand)]
        what: AgentCmd,
    },
    /// Print a Markdown reference of every command and MCP tool.
    AgentReference,
    /// Print shell completions.
    Completions { shell: clap_complete::Shell },
    /// Run the daemon headless.
    Daemon,
    /// Run the MCP server on stdio.
    Mcp,
}

#[derive(Subcommand, Debug)]
pub enum SystemCmd {
    /// Chip, memory and free disk space.
    Info,
}

#[derive(Subcommand, Debug)]
pub enum SettingsCmd {
    /// Show all settings.
    Get,
    /// Change one setting, e.g. `wisemann settings set theme dark`. WiseMann asks you on screen first.
    Set { key: String, value: String },
}

#[derive(Subcommand, Debug)]
pub enum CollectionCmd {
    /// All collections with their counts and progress.
    List,
    /// Create an empty collection.
    Create { name: String },
    /// Rename a collection (by id or name).
    Rename { collection: String, name: String },
    /// Answer only with citations (`on`) or let uncited sentences stay, marked (`off`).
    Strict {
        collection: String,
        #[arg(value_parser = ["on", "off"])]
        mode: String,
    },
    /// Delete a collection and its index. Your files are never touched.
    Delete { collection: String },
    /// Read the folders again now.
    Reindex { collection: String },
    /// Files in a collection and their status.
    Files {
        collection: String,
        /// Only files with this status: queued, indexing, ok, needs_ocr, failed, unsupported.
        #[arg(long)]
        status: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum SourceCmd {
    /// Folders and files added, optionally for one collection.
    List {
        #[arg(long)]
        collection: Option<String>,
    },
    /// Add a folder (with everything inside) or a file to a collection.
    Add {
        collection: String,
        path: std::path::PathBuf,
        /// Don't read subfolders.
        #[arg(long)]
        flat: bool,
    },
    /// Stop using a folder or file (its index is dropped, the file is not touched).
    Remove { id: String },
}

#[derive(Subcommand, Debug)]
pub enum ThreadCmd {
    /// Recent threads, or those matching `--query`.
    List {
        #[arg(long)]
        collection: Option<String>,
        /// Search what was asked and answered.
        #[arg(long)]
        query: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
    /// One thread with its answers and sources.
    Show { id: String },
    /// Delete a thread.
    Delete { id: String },
}

#[derive(Subcommand, Debug)]
pub enum DocumentCmd {
    /// Where a cited passage is in its file (page, section) and its text.
    View { passage: String },
}

#[derive(Subcommand, Debug)]
pub enum ModelCmd {
    /// Recommended models and whether they fit this Mac.
    Catalog,
    /// Downloaded and downloading models.
    List,
    /// Download a model (resumes if interrupted).
    Download { model: String },
    /// Pause a download.
    Pause { model: String },
    /// Delete a model or cancel its download.
    Remove { model: String },
}

#[derive(Subcommand, Debug)]
pub enum AgentCmd {
    /// Apps and scripts that have connected, and whether you approved them.
    Clients,
    /// What other apps did recently (never your document text).
    Activity {
        /// How many entries.
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
}

/// A command-line value: JSON when it parses (`true`, `3`, `{"a":1}`), else plain text (`dark`).
fn parse_value(raw: &str) -> serde_json::Value {
    serde_json::from_str(raw).unwrap_or_else(|_| serde_json::Value::String(raw.to_owned()))
}

impl Command {
    /// The registry action behind a command and its parameters, if it is one.
    pub fn request(&self) -> Option<(&'static str, serde_json::Value)> {
        use serde_json::json;
        Some(match self {
            Command::Status => ("agent_status", json!({})),
            Command::Update => ("update_status", json!({})),
            Command::System {
                what: SystemCmd::Info,
            } => ("system_info", json!({})),
            Command::Settings {
                what: SettingsCmd::Get,
            } => ("settings_get", json!({})),
            Command::Settings {
                what: SettingsCmd::Set { key, value },
            } => ("settings_set", json!({ key: parse_value(value) })),
            Command::Collection { what } => match what {
                CollectionCmd::List => ("collection_list", json!({})),
                CollectionCmd::Create { name } => ("collection_create", json!({ "name": name })),
                CollectionCmd::Rename { collection, name } => (
                    "collection_rename",
                    json!({ "collection": collection, "name": name }),
                ),
                CollectionCmd::Strict { collection, mode } => (
                    "collection_strict",
                    json!({ "collection": collection, "strict": mode == "on" }),
                ),
                CollectionCmd::Delete { collection } => {
                    ("collection_delete", json!({ "collection": collection }))
                }
                CollectionCmd::Reindex { collection } => {
                    ("collection_reindex", json!({ "collection": collection }))
                }
                CollectionCmd::Files { collection, status } => (
                    "collection_files",
                    match status {
                        Some(s) => json!({ "collection": collection, "status": s }),
                        None => json!({ "collection": collection }),
                    },
                ),
            },
            Command::Source { what } => match what {
                SourceCmd::List { collection } => (
                    "source_list",
                    match collection {
                        Some(c) => json!({ "collection": c }),
                        None => json!({}),
                    },
                ),
                SourceCmd::Add {
                    collection,
                    path,
                    flat,
                } => (
                    "source_add",
                    // The daemon has its own working directory, so send an absolute path.
                    json!({
                        "collection": collection,
                        "path": std::path::absolute(path).unwrap_or_else(|_| path.clone()),
                        "recursive": !flat,
                    }),
                ),
                SourceCmd::Remove { id } => ("source_remove", json!({ "id": id })),
            },
            Command::Compare { message } => ("compare", json!({ "message": message })),
            Command::Ask {
                collection,
                question,
                thread,
                model,
                types,
                after,
                before,
            } => {
                let mut p = json!({ "collection": collection, "question": question });
                if !types.is_empty() {
                    p["types"] = json!(types);
                }
                if let Some(a) = after {
                    p["after"] = json!(a);
                }
                if let Some(b) = before {
                    p["before"] = json!(b);
                }
                if let Some(t) = thread {
                    p["thread"] = json!(t);
                }
                if let Some(m) = model {
                    p["model"] = json!(m);
                }
                ("ask", p)
            }
            Command::Document { what } => match what {
                DocumentCmd::View { passage } => ("document_view", json!({ "passage": passage })),
            },
            Command::Thread { what } => match what {
                ThreadCmd::List {
                    collection,
                    query,
                    limit,
                } => {
                    let mut p = json!({ "limit": limit });
                    if let Some(c) = collection {
                        p["collection"] = json!(c);
                    }
                    if let Some(q) = query {
                        p["query"] = json!(q);
                    }
                    ("thread_list", p)
                }
                ThreadCmd::Show { id } => ("thread_get", json!({ "id": id })),
                ThreadCmd::Delete { id } => ("thread_delete", json!({ "id": id })),
            },
            Command::Model { what } => match what {
                ModelCmd::Catalog => ("catalog_list", json!({})),
                ModelCmd::List => ("model_list", json!({})),
                ModelCmd::Download { model } => ("model_download", json!({ "model": model })),
                ModelCmd::Pause { model } => ("model_pause", json!({ "model": model })),
                ModelCmd::Remove { model } => ("model_remove", json!({ "model": model })),
            },
            Command::Agent {
                what: AgentCmd::Clients,
            } => ("agent_client_list", json!({})),
            Command::Agent {
                what: AgentCmd::Activity { limit },
            } => ("agent_activity_list", json!({ "limit": limit })),
            _ => return None,
        })
    }

    /// The registry action name only.
    pub fn action(&self) -> Option<&'static str> {
        self.request().map(|(a, _)| a)
    }
}

/// Every command path in the clap tree that is a registry action (not a helper like `completions`).
pub fn action_paths() -> Vec<Vec<String>> {
    use clap::CommandFactory;
    const HELPERS: &[&str] = &["completions", "agent-reference", "daemon", "mcp", "help"];
    fn walk(cmd: &clap::Command, prefix: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
        let subs: Vec<_> = cmd
            .get_subcommands()
            .filter(|c| c.get_name() != "help")
            .collect();
        if subs.is_empty() {
            out.push(prefix.clone());
            return;
        }
        for c in subs {
            prefix.push(c.get_name().to_owned());
            walk(c, prefix, out);
            prefix.pop();
        }
    }
    let mut out = vec![];
    for c in Cli::command()
        .get_subcommands()
        .filter(|c| !HELPERS.contains(&c.get_name()))
    {
        walk(c, &mut vec![c.get_name().to_owned()], &mut out);
    }
    out
}

/// CLI paths that exist in the clap tree, e.g. `["system", "info"]`.
pub fn has_path(path: &[&str]) -> bool {
    use clap::CommandFactory;
    let mut cmd = Cli::command();
    for seg in path {
        match cmd.find_subcommand(seg) {
            Some(c) => cmd = c.clone(),
            None => return false,
        }
    }
    true
}

/// Human output for a result. `--json` bypasses this.
pub fn render(action: &str, v: &serde_json::Value, s: &wm_i18n::Strings) -> String {
    let text = |x: &serde_json::Value| x.as_str().unwrap_or("?").to_owned();
    match action {
        "agent_status" => {
            let mut a = wm_i18n::FluentArgs::new();
            a.set("version", text(&v["version"]));
            s.get_args("cli-status-on", Some(&a))
        }
        "update_status" => {
            let mut a = wm_i18n::FluentArgs::new();
            a.set("current", text(&v["current"]));
            a.set("latest", text(&v["latest"]));
            a.set("url", text(&v["url"]));
            a.set("why", text(&v["error"]));
            let key = if v["enabled"] != true {
                "cli-update-off"
            } else if v["error"].is_string() {
                "cli-update-failed"
            } else if v["available"] == true {
                "cli-update-available"
            } else if v["latest"].is_null() {
                "cli-update-unknown"
            } else {
                "cli-update-current"
            };
            s.get_args(key, Some(&a))
        }
        "system_info" => format!(
            "{}\nmacOS {}\n{} GB memory\n{}",
            text(&v["chip"]),
            text(&v["macos_version"]),
            v["memory_bytes"].as_u64().unwrap_or(0) / 1_073_741_824,
            v["disk_free_bytes"]
                .as_u64()
                .map(|b| format!("{} GB free", b / 1_000_000_000))
                .unwrap_or_default()
        ),
        "settings_get" => v
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(k, x)| format!("{k}: {x}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default(),
        "settings_set" => s.get("cli-settings-changed"),
        "collection_list" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|c| {
                    let mut args = wm_i18n::FluentArgs::new();
                    args.set("name", text(&c["name"]));
                    args.set("files", c["stats"]["files"].as_u64().unwrap_or(0));
                    args.set("passages", c["stats"]["passages"].as_u64().unwrap_or(0));
                    args.set("pending", c["stats"]["pending"].as_u64().unwrap_or(0));
                    s.get_args("cli-collection-line", Some(&args))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-collections"),
        },
        "collection_files" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|f| {
                    let why = f["error_code"]
                        .as_str()
                        .map(|c| format!(" ({c})"))
                        .unwrap_or_default();
                    format!("{}  {}{}", text(&f["status"]), text(&f["path"]), why)
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-files"),
        },
        "source_list" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|x| {
                    format!(
                        "{}  {}  {}",
                        text(&x["id"]),
                        text(&x["kind"]),
                        text(&x["path"])
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-sources"),
        },
        "source_add" => s.get("cli-indexing-started"),
        "collection_create" => text(&v["id"]),
        "collection_rename" | "collection_strict" | "collection_delete" | "collection_reindex" | "source_remove" => {
            s.get("cli-done")
        }
        "ask" => render_answer(v, s),
        "compare" => render_comparison(v, s),
        "document_view" => {
            let page = match (v["page"].as_u64(), v["pages"].as_u64()) {
                (Some(p), Some(n)) => format!("{p} / {n}"),
                (Some(p), None) => p.to_string(),
                _ => String::new(),
            };
            let mut head = text(&v["file_name"]);
            if !page.is_empty() {
                let mut a = wm_i18n::FluentArgs::new();
                a.set("page", page);
                head = format!("{head}  {}", s.get_args("cli-document-page", Some(&a)));
            }
            if let Some(sec) = v["section"].as_str() {
                head = format!("{head}  {sec}");
            }
            if v["recognised"] == true {
                head = format!("{head}  ({})", s.get("cli-recognised"));
            }
            if v["file_exists"] == false {
                head = format!("{head}\n{}", s.get("cli-document-missing"));
            }
            format!("{head}\n\n{}", text(&v["text"]))
        }
        "thread_list" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|t| format!("{}  {}", text(&t["id"]), text(&t["title"])))
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-threads"),
        },
        "thread_get" => v["messages"]
            .as_array()
            .map(|ms| {
                ms.iter()
                    .map(|m| {
                        if m["role"] == "user" {
                            format!("> {}", text(&m["content"]))
                        } else {
                            render_answer(
                                &serde_json::json!({
                                    "status": m["status"], "text": m["content"], "citations": m["citations"],
                                    "removed_sentences": 0
                                }),
                                s,
                            )
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n")
            })
            .unwrap_or_default(),
        "thread_delete" => s.get("cli-done"),
        "catalog_list" => match v.as_array() {
            Some(a) => a
                .iter()
                .map(|m| {
                    let fit = text(&m["fit"]);
                    format!(
                        "{}{}  {:.1} GB download, about {:.1} GB memory  [{}]{}",
                        text(&m["id"]),
                        if m["recommended"] == true { " *" } else { "" },
                        m["size_bytes"].as_f64().unwrap_or(0.0) / 1e9,
                        m["estimate_bytes"].as_f64().unwrap_or(0.0) / 1e9,
                        fit,
                        if m["installed"] == true {
                            " installed"
                        } else {
                            ""
                        },
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            None => String::new(),
        },
        "model_list" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|m| {
                    let pct = match m["size_bytes"].as_u64().filter(|s| *s > 0) {
                        Some(s) => m["downloaded_bytes"].as_u64().unwrap_or(0) * 100 / s,
                        None => 0,
                    };
                    let why = m["error_code"]
                        .as_str()
                        .map(|c| format!(" ({c})"))
                        .unwrap_or_default();
                    format!(
                        "{}  {}  {}%{}",
                        text(&m["id"]),
                        text(&m["status"]),
                        pct,
                        why
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-models"),
        },
        "model_download" => s.get("cli-download-started"),
        "model_pause" | "model_remove" => s.get("cli-done"),
        "agent_client_list" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|c| {
                    let state = if c["approved"] == true {
                        s.get("cli-client-approved")
                    } else {
                        s.get("cli-client-waiting")
                    };
                    format!("{}  {}  ({state})", text(&c["name"]), text(&c["path"]))
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-clients"),
        },
        "agent_activity_list" => match v.as_array() {
            Some(a) if !a.is_empty() => a
                .iter()
                .map(|e| {
                    format!(
                        "{}  {}  {}  {}",
                        e["at"],
                        text(&e["client"]),
                        text(&e["action"]),
                        text(&e["result"])
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => s.get("cli-no-activity"),
        },
        _ => serde_json::to_string_pretty(v).unwrap_or_default(),
    }
}

/// An answer as text: the answer, then its numbered sources. "Not found" says so and nothing else.
fn render_comparison(v: &serde_json::Value, s: &wm_i18n::Strings) -> String {
    let text = |x: &serde_json::Value| x.as_str().unwrap_or("").to_owned();
    let mut out = String::new();
    if !text(&v["title"]).is_empty() {
        out.push_str(&format!("{}\n\n", text(&v["title"])));
    }
    if !text(&v["summary"]).is_empty() {
        out.push_str(&format!("{}\n\n", text(&v["summary"])));
    }
    for c in v["columns"].as_array().into_iter().flatten() {
        let loc = match (c["page"].as_u64(), c["section"].as_str()) {
            (Some(p), _) => format!(" · page {p}"),
            (None, Some(sec)) => format!(" · {sec}"),
            _ => String::new(),
        };
        let scan = if c["recognised"] == true {
            format!(" ({})", s.get("cli-recognised"))
        } else {
            String::new()
        };
        let replaced = c["superseded_by"]
            .as_u64()
            .map(|n| format!(" ({} [{n}])", s.get("cli-compare-superseded")))
            .unwrap_or_default();
        out.push_str(&format!(
            "[{}] {}{}{}{}\n",
            c["n"],
            text(&c["file_name"]),
            loc,
            scan,
            replaced
        ));
    }
    for r in v["rows"].as_array().into_iter().flatten() {
        let cells: Vec<String> = r["cells"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| format!("[{}] {}", c["n"], text(&c["text"])))
            .collect();
        out.push_str(&format!("\n{}: {}", text(&r["aspect"]), cells.join(" | ")));
    }
    out.trim_end().to_owned()
}

fn render_answer(v: &serde_json::Value, s: &wm_i18n::Strings) -> String {
    let text = |x: &serde_json::Value| x.as_str().unwrap_or("").to_owned();
    if v["status"] == "not_found" {
        return s.get("cli-not-found");
    }
    let mut out = text(&v["text"]);
    if let Some(cs) = v["citations"].as_array().filter(|c| !c.is_empty()) {
        out.push_str(&format!("\n\n{}", s.get("cli-sources")));
        for c in cs {
            let loc = match (c["page"].as_u64(), c["section"].as_str()) {
                (Some(p), _) => format!(" · page {p}"),
                (None, Some(sec)) => format!(" · {sec}"),
                _ => String::new(),
            };
            let scan = if c["recognised"] == true {
                format!(" ({})", s.get("cli-recognised"))
            } else {
                String::new()
            };
            out.push_str(&format!(
                "\n[{}] {}{}{}",
                c["n"],
                text(&c["file_name"]),
                loc,
                scan
            ));
        }
    }
    if let Some(n) = v["removed_sentences"].as_u64().filter(|n| *n > 0) {
        let mut a = wm_i18n::FluentArgs::new();
        a.set("count", n);
        out.push_str(&format!(
            "\n\n{}",
            s.get_args("cli-removed-sentences", Some(&a))
        ));
    }
    out
}
