//! The Ask screen (FR-ASK-01 to FR-ASK-05, FR-ASK-10): a thread of questions and cited answers, the
//! sources of the selected answer beside it, and the composer. Every answer is `complete` with citations
//! or `not_found` with no text; nothing else is ever rendered as an answer.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use wm_i18n::{FluentArgs, Strings};
use wm_types::{Answer, AppError, Collection, ErrorCode, SourceCard};

use crate::answer::{excerpt, segments, Seg};
use crate::core;
use crate::icons::{icon_svg, Icon};
use wm_types::ThreadSummary;

/// One exchange on screen.
#[derive(Clone, PartialEq)]
struct Turn {
    question: String,
    outcome: Outcome,
}

/// "At a glance": what a collection holds, shown in the panel until the first question is asked.
#[component]
fn Glance(
    stats: wm_types::CollectionStats,
    t: Memo<Strings>,
    on_manage: Callback<()>,
) -> impl IntoView {
    let mut types: Vec<(String, u32)> = stats
        .types
        .iter()
        .map(|(k, v)| (k.to_uppercase(), *v))
        .collect();
    types.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let types = types
        .into_iter()
        .take(3)
        .map(|(k, _)| k)
        .collect::<Vec<_>>()
        .join(", ");
    let updated = stats.last_indexed;
    let (files, passages) = (stats.files, stats.passages);
    view! {
        <div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--wm-space-2)">
            <div class="wm-stat"><div class="wm-stat__label">{move || t.with(|t| t.get("glance-files"))}</div><div class="wm-stat__value">{files}</div></div>
            <div class="wm-stat"><div class="wm-stat__label">{move || t.with(|t| t.get("glance-passages"))}</div><div class="wm-stat__value">{passages}</div></div>
            <div class="wm-stat"><div class="wm-stat__label">{move || t.with(|t| t.get("glance-types"))}</div><div class="wm-stat__value">{types}</div></div>
            <div class="wm-stat"><div class="wm-stat__label">{move || t.with(|t| t.get("glance-updated"))}</div>
                <div class="wm-stat__value">{move || updated.map(|ts| t.with(|t| ago(t, ts)))}</div></div>
        </div>
        <a href="#" class="wm-text-small" style="font-weight: 500" on:click=move |ev| { ev.prevent_default(); on_manage.run(()); }>
            {move || t.with(|t| t.get("glance-manage"))}
        </a>
    }
}

/// "2 min ago", "3 h ago", "4 d ago" for a unix time.
fn ago(t: &Strings, ts: i64) -> String {
    let secs = ((js_sys::Date::now() / 1000.0) as i64 - ts).max(0);
    match secs {
        0..=59 => t.get("ago-now"),
        60..=3599 => tr(t, "ago-min", &[("n", &(secs / 60).to_string())]),
        3600..=86399 => tr(t, "ago-hour", &[("n", &(secs / 3600).to_string())]),
        _ => tr(t, "ago-day", &[("n", &(secs / 86400).to_string())]),
    }
}

/// The two tabs of the right-hand panel.
#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Sources,
    History,
}

#[derive(Clone, PartialEq)]
enum Outcome {
    Pending,
    Answer(Answer),
    Failed(AppError),
}

/// A source's location line, with "recognised from a scan" added when its text came from recognition (FR-COL-08).
pub fn with_scan(loc: String, recognised: bool, t: &Strings) -> String {
    match (recognised, loc.is_empty()) {
        (false, _) => loc,
        (true, true) => t.get("source-recognised"),
        (true, false) => format!("{loc} · {}", t.get("source-recognised")),
    }
}

pub fn tr(t: &Strings, key: &str, args: &[(&str, &str)]) -> String {
    let mut a = FluentArgs::new();
    for (k, v) in args {
        // Whole numbers go in as numbers so Fluent plural selectors work; everything else stays text.
        match v.parse::<i64>() {
            Ok(n) => a.set(*k, n),
            Err(_) => a.set(*k, v.to_string()),
        }
    }
    t.get_args(key, Some(&a))
}

/// Open an indexed file in its default app.
fn open_source(path: String) {
    spawn_local(async move {
        let _ = core::command("open_path", json!({ "path": path })).await;
    });
}

#[component]
fn Sources(
    cards: Vec<SourceCard>,
    selected: ReadSignal<Option<u32>>,
    set_selected: WriteSignal<Option<u32>>,
    viewing: RwSignal<Option<crate::viewer::ViewTarget>>,
    t: Memo<Strings>,
) -> impl IntoView {
    view! {
        <ol class="wm-sources" style="list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--wm-space-3)">
            {cards.into_iter().map(|c| {
                let n = c.n;
                let (before, cited, after) = excerpt(&c.text, c.span_start, c.span_end);
                let loc = match (c.page, c.section.clone()) {
                    (Some(p), _) => t.with(|t| tr(t, "source-page", &[("page", &p.to_string())])),
                    (None, Some(s)) => s,
                    _ => String::new(),
                };
                let loc = t.with(|t| with_scan(loc, c.recognised, t));
                let (path, changed) = (c.path.clone(), c.file_changed);
                let target = crate::viewer::ViewTarget {
                    passage_id: c.passage_id.clone(),
                    path: c.path.clone(),
                    file_name: c.file_name.clone(),
                    page: c.page,
                    section: c.section.clone(),
                    passage: c.text.clone(),
                    quote: cited.clone(),
                    file_changed: c.file_changed,
                    recognised: c.recognised,
                };
                view! {
                    <li id=format!("source-{n}") class="wm-source"
                        aria-selected=move || (selected.get() == Some(n)).to_string()
                        on:click=move |_| set_selected.set(Some(n))>
                        <div class="wm-source__head">
                            <span class="wm-citation">{n}</span>
                            <span>{c.file_name.clone()}</span>
                        </div>
                        <div class="wm-source__loc">{loc}</div>
                        {if c.file_changed {
                            view! { <p class="wm-source__excerpt">{move || t.with(|t| t.get("source-file-changed"))}</p> }.into_any()
                        } else if crate::md::is_markdown(&c.file_name) {
                            // A Markdown source shows as the Markdown it is (tables, lists, code).
                            view! { <div class="wm-source__excerpt wm-md" inner_html=crate::md::render(&c.text, (c.span_start as usize, c.span_end as usize))></div> }.into_any()
                        } else {
                            view! { <p class="wm-source__excerpt">{before}<mark>{cited}</mark>{after}</p> }.into_any()
                        }}
                        // On the selected card: open the file in its default app (FR-ASK-06).
                        {move || (selected.get() == Some(n) && !changed && !path.is_empty()).then(|| {
                            let target = target.clone();
                            view! {
                                <a href="#" class="wm-text-small" style="font-weight: 500"
                                    on:click=move |ev| { ev.prevent_default(); ev.stop_propagation(); viewing.set(Some(target.clone())); }>
                                    {t.with(|t| t.get("ask-open-at"))}
                                </a>
                            }
                        })}
                    </li>
                }
            }).collect_view()}
        </ol>
    }
}

#[component]
fn AnswerView(
    answer: Answer,
    collection: String,
    searched: u32,
    set_selected: WriteSignal<Option<u32>>,
    panel: RwSignal<Panel>,
    turn_ix: usize,
    focus: RwSignal<Option<usize>>,
    t: Memo<Strings>,
    on_compare: Callback<(String, String)>,
    on_reword: Callback<String>,
    question: String,
) -> impl IntoView {
    let stopped = answer.status == "stopped";
    let md = crate::answer::answer_markdown(&question, &answer.text, &answer.citations);
    let file_name = {
        let slug: String = question
            .chars()
            .map(|c| {
                if c.is_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .split('-')
            .filter(|w| !w.is_empty())
            .take(6)
            .collect::<Vec<_>>()
            .join("-");
        format!("{}.md", if slug.is_empty() { "answer" } else { &slug })
    };
    let (copied, saved) = (RwSignal::new(false), RwSignal::new(false));
    // These cards are rebuilt when the answers change: a copy or save that ends after that touches nothing.
    let alive = core::Alive::new();
    let ids = (answer.thread_id.clone(), answer.message_id.clone());
    // Comparing needs two or more different cited passages (two numbers can be in one passage).
    let can_compare = {
        let mut ids = answer
            .citations
            .iter()
            .map(|c| &c.passage_id)
            .collect::<Vec<_>>();
        ids.sort();
        ids.dedup();
        ids.len() >= 2
    };
    if stopped && (answer.citations.is_empty() || answer.text.is_empty()) {
        return view! {
            <article class="wm-answer wm-answer--not-found">
                <p>{move || t.with(|t| t.get("ask-stopped-empty"))}</p>
            </article>
        }
        .into_any();
    }
    if (answer.status != "complete" && !stopped) || answer.citations.is_empty() {
        // Cited or silent: no citations means "not found", never a guess.
        return view! {
            <article class="wm-answer wm-answer--not-found">
                <h2 class="wm-text-heading">{move || t.with(|t| t.get("ask-not-found-title"))}</h2>
                <p>{move || t.with(|t| tr(t, "ask-not-found-body", &[("collection", &collection)]))}</p>
                <div class="wm-btn-group">
                    <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| on_reword.run(question.clone())>
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Edit, 16)></span>
                        {move || t.with(|t| t.get("ask-reword"))}
                    </button>
                </div>
            </article>
        }
        .into_any();
    }
    let body = segments(&answer.text);
    view! {
        <article class="wm-answer">
            <div class="wm-answer__body">
                <p>
                    {body.into_iter().map(|s| match s {
                        Seg::Text(x) => view! { {x} }.into_any(),
                        Seg::Cite(n) => view! {
                            <a class="wm-citation" href=format!("#source-{n}")
                                aria-label=move || t.with(|t| tr(t, "sources-title", &[]))
                                on:click=move |_| { focus.set(Some(turn_ix)); set_selected.set(Some(n)); panel.set(Panel::Sources); }>{n}</a>
                        }.into_any(),
                    }).collect_view()}
                </p>
            </div>
            <div class="wm-answer__meta">
                {stopped.then(|| view! { <span class="wm-badge wm-badge--warning">{move || t.with(|t| t.get("ask-stopped"))}</span> })}
                {move || t.with(|t| {
                    let mut a = FluentArgs::new();
                    a.set("count", searched as i64);
                    t.get_args("ask-searched", Some(&a))
                })}
                <button type="button" class="wm-btn wm-btn--sm wm-btn--ghost" style="margin-left: var(--wm-space-3)" on:click={
                    let (md, alive) = (md.clone(), alive.clone());
                    move |_| {
                        let (md, alive) = (md.clone(), alive.clone());
                        spawn_local(async move {
                            if let Some(w) = web_sys::window() {
                                if wasm_bindgen_futures::JsFuture::from(w.navigator().clipboard().write_text(&md)).await.is_ok() && alive.ok() {
                                    copied.set(true);
                                }
                            }
                        });
                    }}>
                    <span class="wm-icon" aria-hidden="true" inner_html=move || icon_svg(if copied.get() { Icon::Check } else { Icon::Copy }, 16)></span>
                    {move || t.with(|t| t.get(if copied.get() { "ask-copied" } else { "ask-copy" }))}
                </button>
                <button type="button" class="wm-btn wm-btn--sm wm-btn--ghost" on:click={
                    let (md, name, alive) = (md.clone(), file_name.clone(), alive.clone());
                    move |_| {
                        let (md, name, alive) = (md.clone(), name.clone(), alive.clone());
                        spawn_local(async move {
                            if core::save_text(&name, &md).await && alive.ok() {
                                saved.set(true);
                            }
                        });
                    }}>
                    <span class="wm-icon" aria-hidden="true" inner_html=move || icon_svg(if saved.get() { Icon::Check } else { Icon::Download }, 16)></span>
                    {move || t.with(|t| t.get(if saved.get() { "ask-saved" } else { "ask-export" }))}
                </button>
                {can_compare.then(|| {
                    let ids = ids.clone();
                    view! {
                        <button type="button" class="wm-btn wm-btn--sm wm-btn--ghost" style="margin-left: var(--wm-space-3)"
                            on:click=move |_| on_compare.run(ids.clone())>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Compare, 16)></span>
                            {move || t.with(|t| t.get("ask-compare"))}
                        </button>
                    }
                })}
            </div>
        </article>
    }
    .into_any()
}

#[component]
pub fn AskScreen(
    collection: Collection,
    t: Memo<Strings>,
    on_manage: Callback<()>,
    /// "See all history": open the History screen.
    on_history: Callback<()>,
    /// "Compare side by side" on an answer: (thread id, message id).
    on_compare: Callback<(String, String)>,
    /// Go to the AI models screen (error actions).
    on_models: Callback<()>,
    /// Resume this conversation (from History) instead of starting a new one.
    open_thread: Option<String>,
) -> impl IntoView {
    let (turns, set_turns) = signal(Vec::<Turn>::new());
    let (thread, set_thread) = signal(None::<String>);
    let (text, set_text) = signal(String::new());
    let (selected, set_selected) = signal(None::<u32>);
    // Which answer the sources panel shows: the one whose citation was clicked (by position in the thread);
    // `None` follows the newest answer. Citation numbers start at 1 in every answer, as in the design.
    let focus = RwSignal::new(None::<usize>);
    // Streaming (FR-ASK-02): the draft as it is written, whether sources are being checked, and which request
    // is live. Events carry the request id, so a late piece from an earlier question is ignored.
    let stream_text = RwSignal::new(String::new());
    let progress = crate::thinking::Progress::new();
    let request = RwSignal::new(None::<String>);
    let demo_stop = RwSignal::new(false);
    // Filters (FR-ASK-07): which file types and how recent. They apply to the next question asked.
    let types = RwSignal::new(Vec::<String>::new());
    let days = RwSignal::new(0u32); // 0 = any date
    let menu = RwSignal::new(0u8); // 0 closed, 1 types, 2 date
    let type_options: Vec<String> = collection.stats.types.keys().cloned().collect();
    let alive = core::Alive::new();
    // The answer is written by a task that can outlive this screen (the user opens History while it works);
    // it must not touch the screen's signals once they are gone.
    let mounted = alive.clone();
    // The same flag for closures that must stay `Copy`.
    let mounted_sv = StoredValue::new(alive.clone());
    {
        let live = alive.clone();
        core::listen_ask_progress(move |req, kind, data| {
            if !live.ok() || request.get_untracked().as_deref() != Some(req.as_str()) {
                return;
            }
            match kind.as_str() {
                "piece" => {
                    stream_text.update(|t| t.push_str(&data));
                    if !crate::answer::visible_draft(&stream_text.get_untracked())
                        .trim()
                        .is_empty()
                    {
                        progress.writing();
                    }
                }
                "phase" => progress.phase(&data),
                _ => {}
            }
        });
    }
    let busy = Memo::new(move |_| {
        turns
            .get()
            .last()
            .is_some_and(|t| t.outcome == Outcome::Pending)
    });
    let name = collection.name.clone();
    let searched = collection.stats.files;
    let strict = RwSignal::new(collection.strict_citations);
    // Careful mode is a global setting (on unless the saved settings say otherwise).
    let careful = RwSignal::new(true);
    let screen = alive.clone();
    spawn_local(async move {
        if let Ok(s) = core::action("settings_get", json!({})).await {
            if let (true, Some(v)) = (screen.ok(), s.get("careful").and_then(|v| v.as_bool())) {
                careful.set(v);
            }
        }
    });
    let id = collection.id.clone();

    // Load a saved conversation into this screen (from History, or from the panel's History tab).
    let load_thread = move |tid: String| {
        if !core::available() {
            return;
        }
        let screen = mounted_sv.get_value();
        spawn_local(async move {
            let Ok(v) = core::action("thread_get", json!({ "id": tid })).await else {
                return;
            };
            if !screen.ok() {
                return;
            }
            let Ok(th) = serde_json::from_value::<wm_types::Thread>(v) else {
                return;
            };
            let mut loaded = Vec::<Turn>::new();
            let mut question = None::<String>;
            for m in th.messages {
                match m.role.as_str() {
                    "user" => question = Some(m.content),
                    _ => {
                        if let Some(q) = question.take() {
                            loaded.push(Turn {
                                question: q,
                                outcome: Outcome::Answer(Answer {
                                    thread_id: th.summary.id.clone(),
                                    message_id: m.id,
                                    status: m.status,
                                    text: m.content,
                                    citations: m.citations,
                                    removed_sentences: 0,
                                    model_id: None,
                                    latency_ms: 0,
                                }),
                            });
                        }
                    }
                }
            }
            set_selected.set(loaded.iter().rev().find_map(|t| match &t.outcome {
                Outcome::Answer(a) => a.citations.first().map(|c| c.n),
                _ => None,
            }));
            focus.set(None);
            set_thread.set(Some(th.summary.id));
            set_turns.set(loaded);
        });
    };
    if let Some(tid) = open_thread {
        load_thread(tid);
    }

    // The panel's History tab: this collection's past questions, filtered as you type.
    let panel = RwSignal::new(Panel::Sources);
    // The document viewer: set to open a cited file at its page.
    let viewing = RwSignal::new(None::<crate::viewer::ViewTarget>);
    let threads = RwSignal::new(Vec::<ThreadSummary>::new());
    let hist_filter = RwSignal::new(String::new());
    let collection_id = StoredValue::new(id.clone());
    let reload_threads = move || {
        if !core::available() {
            if crate::query("demo").is_some() {
                threads.set(crate::history::demo((js_sys::Date::now() / 1000.0) as i64));
            }
            return;
        }
        let cid = collection_id.get_value();
        let screen = mounted_sv.get_value();
        spawn_local(async move {
            if let Ok(v) =
                core::action("thread_list", json!({ "collection": cid, "limit": 50 })).await
            {
                if let (true, Ok(l)) = (screen.ok(), serde_json::from_value(v)) {
                    threads.set(l);
                }
            }
        });
    };
    reload_threads();

    let submit = {
        let id = id.clone();
        move || {
            let q = text.get_untracked().trim().to_owned();
            if q.is_empty() || busy.get_untracked() {
                return;
            }
            set_text.set(String::new());
            set_turns.update(|v| {
                v.push(Turn {
                    question: q.clone(),
                    outcome: Outcome::Pending,
                })
            });
            let (id, th) = (id.clone(), thread.get_untracked());
            let filter = {
                let (ty, d) = (types.get_untracked(), days.get_untracked());
                (!ty.is_empty() || d > 0).then(|| {
                    let after = (d > 0)
                        .then(|| (js_sys::Date::now() / 1000.0) as i64 - i64::from(d) * 86_400);
                    json!({ "types": ty, "modified_after": after })
                })
            };
            let req = format!("q{}", js_sys::Date::now() as u64);
            request.set(Some(req.clone()));
            stream_text.set(String::new());
            progress.reset();
            demo_stop.set(false);
            let mounted = mounted.clone();
            spawn_local(async move {
                let gone = {
                    let m = mounted.clone();
                    move || !m.ok()
                };
                let res = if core::available() {
                    core::ask_stream(&req, &id, &q, th.as_deref(), filter).await
                } else {
                    // `?demo=1` in a plain browser: a canned answer, streamed word by word so the screen
                    // (and Stop) can be reviewed.
                    let full = demo_answer(&q);
                    let words: Vec<String> = full["text"]
                        .as_str()
                        .unwrap_or_default()
                        .split(' ')
                        .map(str::to_owned)
                        .collect();
                    let slow = crate::query("slow").is_some();
                    if crate::query("warm").is_some() {
                        progress.phase(r#"{"phase":"warming"}"#);
                        core::sleep(1800).await;
                    if gone() {
                        return;
                    }
                    }
                    if gone() {
                        return;
                    }
                    progress.phase(r#"{"phase":"searching","documents":46}"#);
                    core::sleep(900).await;
                    if gone() {
                        return;
                    }
                    progress.phase(r#"{"phase":"reading","passages":12,"documents":4,"files":["Acme_Supply_2024.pdf","Northwind_SaaS_Terms.docx","Northwind_Amendment_2025.pdf","Globex_NDA.pdf"]}"#);
                    core::sleep(if slow { 34_000 } else { 2200 }).await;
                    if gone() {
                        return;
                    }
                    for w in &words {
                        if demo_stop.get_untracked() {
                            break;
                        }
                        stream_text.update(|t| {
                            t.push_str(w);
                            t.push(' ');
                        });
                        progress.writing();
                        core::sleep(90).await;
                    if gone() {
                        return;
                    }
                    }
                    progress.phase(r#"{"phase":"verifying"}"#);
                    core::sleep(700).await;
                    if gone() {
                        return;
                    }
                    if demo_stop.get_untracked() && !words.is_empty() {
                        let mut a = full.clone();
                        a["status"] = json!("stopped");
                        a["text"] = json!(words[..words.len().min(9)].join(" ") + " [1].");
                        Ok(a)
                    } else {
                        Ok(full)
                    }
                }
                .and_then(|v| {
                    serde_json::from_value::<Answer>(v)
                        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))
                });
                if gone() {
                    return;
                }
                let outcome = match res {
                    Ok(a) => {
                        set_thread.set(Some(a.thread_id.clone()));
                        focus.set(None);
                        set_selected.set(a.citations.first().map(|c| c.n));
                        Outcome::Answer(a)
                    }
                    Err(e) => Outcome::Failed(e),
                };
                set_turns.update(|v| {
                    if let Some(last) = v.last_mut() {
                        last.outcome = outcome;
                    }
                });
                reload_threads();
            });
        }
    };
    // "Try different words": the question goes back into the box to edit.
    let on_reword = Callback::new(move |q: String| {
        set_text.set(q);
        core::focus_element("ask");
    });
    let stop = Callback::new(move |()| {
        demo_stop.set(true);
        if let Some(r) = request.get_untracked() {
            spawn_local(async move {
                core::ask_cancel(&r).await;
            });
        }
    });
    let submit2 = submit.clone();
    // "Try again" on an error: drop the failed turn and ask the same question again.
    let retry = {
        let again = submit.clone();
        Callback::new(move |q: String| {
            set_turns.update(|v| {
                v.pop();
            });
            set_text.set(q);
            again();
        })
    };

    // A new question, and its answer when it arrives, scroll the newest question to the top of the thread, so the
    // reader sees the answer without scrolling. The scroll touches the page only (no signal is read in it), so
    // it is harmless if this screen is gone by the next frame.
    Effect::new(move |_| {
        let key = turns.with(|t| {
            (
                t.len(),
                t.last().map(|x| matches!(x.outcome, Outcome::Pending)),
            )
        });
        if key.0 > 0 {
            let id = format!("turn-{}", key.0 - 1);
            request_animation_frame(move || core::scroll_to_top_of(&id));
        }
    });

    // The sources panel shows the answer whose citation was clicked, else the newest answer that has any.
    let latest_sources = move || {
        let all = turns.get();
        if let Some(Turn {
            outcome: Outcome::Answer(a),
            ..
        }) = focus.get().and_then(|i| all.get(i))
        {
            if !a.citations.is_empty() {
                return Some(a.citations.clone());
            }
        }
        all.iter().rev().find_map(|t| match &t.outcome {
            Outcome::Answer(a) if !a.citations.is_empty() => Some(a.citations.clone()),
            _ => None,
        })
    };

    let glance_stats = StoredValue::new(collection.stats.clone());

    // Cmd+] moves to the next citation; Cmd+Return opens the selected one (FR-SET-05).
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if !ev.meta_key() || ev.alt_key() || ev.ctrl_key() {
            return;
        }
        let Some(cards) = latest_sources() else {
            return;
        };
        match ev.key().as_str() {
            "]" => {
                ev.prevent_default();
                let at = cards
                    .iter()
                    .position(|c| Some(c.n) == selected.get_untracked());
                let next = cards[at.map_or(0, |i| (i + 1) % cards.len())].n;
                set_selected.set(Some(next));
                core::scroll_into_view(&format!("source-{next}"));
            }
            "Enter" => {
                if let Some(c) = cards.iter().find(|c| Some(c.n) == selected.get_untracked()) {
                    if !c.file_changed && !c.path.is_empty() {
                        ev.prevent_default();
                        open_source(c.path.clone());
                    }
                }
            }
            _ => {}
        }
    });
    // Removed with the screen (see the viewer): a stale listener panics on the next key press.
    on_cleanup(move || keys.remove());

    view! {
        <div style="display: flex; flex: 1; min-height: 0">
            <crate::viewer::Viewer target=viewing t=t />
            <section class="wm-chat" style="flex: 1; min-width: 0; display: flex; flex-direction: column">
                <header class="wm-main__header">
                    <div>
                        <div class="wm-text-caption">{move || t.with(|t| t.get("ask-caption"))}</div>
                        <h1 class="wm-text-title" style="margin: var(--wm-space-1) 0 0">{name.clone()}</h1>
                    </div>
                    <div class="wm-btn-group" style="position: relative; align-items: center">
                        <button type="button" class="wm-btn wm-btn--sm" aria-haspopup="menu" aria-expanded=move || (menu.get() == 1).to_string()
                            aria-label=move || t.with(|t| t.get("ask-filter-menu"))
                            on:click=move |_| menu.update(|m| *m = if *m == 1 { 0 } else { 1 })>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Filter, 16)></span>
                            {move || { let ty = types.get(); if ty.is_empty() { t.with(|t| t.get("ask-filter-type")) } else { ty.iter().map(|x| x.to_uppercase()).collect::<Vec<_>>().join(", ") } }}
                        </button>
                        <button type="button" class="wm-btn wm-btn--sm" aria-haspopup="menu" aria-expanded=move || (menu.get() == 2).to_string()
                            aria-label=move || t.with(|t| t.get("ask-filter-date-menu"))
                            on:click=move |_| menu.update(|m| *m = if *m == 2 { 0 } else { 2 })>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Calendar, 16)></span>
                            {move || t.with(|t| t.get(match days.get() { 7 => "ask-date-week", 30 => "ask-date-month", 365 => "ask-date-year", _ => "ask-filter-date" }))}
                        </button>
                        <Show when=move || menu.get() == 1>
                            <div class="wm-menu" role="menu" style="position: absolute; right: 0; top: 100%; z-index: 20">
                                {type_options.clone().into_iter().map(|ty| {
                                    let (a, b, label) = (ty.clone(), ty.clone(), ty.to_uppercase());
                                    view! { <button type="button" role="menuitemcheckbox" class="wm-menu__item"
                                        aria-checked=move || types.with(|v| v.contains(&a)).to_string()
                                        on:click=move |_| types.update(|v| if let Some(i) = v.iter().position(|x| *x == b) { v.remove(i); } else { v.push(b.clone()); })>
                                        <span class="wm-icon" aria-hidden="true" inner_html=move || icon_svg(if types.with(|v| v.contains(&ty)) { Icon::Check } else { Icon::File }, 18)></span>{label}
                                    </button> }
                                }).collect_view()}
                            </div>
                        </Show>
                        <Show when=move || menu.get() == 2>
                            <div class="wm-menu" role="menu" style="position: absolute; right: 0; top: 100%; z-index: 20">
                                {[(0u32, "ask-filter-date"), (7, "ask-date-week"), (30, "ask-date-month"), (365, "ask-date-year")].into_iter().map(|(n, key)| view! {
                                    <button type="button" role="menuitemradio" class="wm-menu__item" aria-checked=move || (days.get() == n).to_string()
                                        on:click=move |_| { days.set(n); menu.set(0); }>
                                        <span class="wm-icon" aria-hidden="true" inner_html=move || icon_svg(if days.get() == n { Icon::Check } else { Icon::Calendar }, 18)></span>
                                        {move || t.with(|t| t.get(key))}
                                    </button>
                                }).collect_view()}
                            </div>
                        </Show>
                    <button type="button" class="wm-btn wm-btn--sm" role="switch" aria-checked=move || strict.get().to_string()
                        title=move || t.with(|t| t.get("col-strict-d"))
                        on:click={
                            let id = id.clone();
                            move |_| {
                                let on = !strict.get_untracked();
                                strict.set(on);
                                let id = id.clone();
                                spawn_local(async move {
                                    let _ = core::action("collection_strict", json!({ "collection": id, "strict": on })).await;
                                });
                            }
                        }>
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ShieldCheck, 16)></span>
                        {move || t.with(|t| t.get(if strict.get() { "ask-strict-on" } else { "ask-strict-off" }))}
                    </button>
                    <button type="button" class="wm-btn wm-btn--sm" role="switch" aria-checked=move || careful.get().to_string()
                        title=move || t.with(|t| t.get("ask-careful-d"))
                        on:click=move |_| {
                            let on = !careful.get_untracked();
                            careful.set(on);
                            spawn_local(async move {
                                let _ = core::action("settings_set", json!({ "careful": on })).await;
                            });
                        }>
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Check, 16)></span>
                        {move || t.with(|t| t.get(if careful.get() { "ask-careful-on" } else { "ask-careful-off" }))}
                    </button>
                    <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| on_manage.run(())>
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Folder, 16)></span>
                        {move || t.with(|t| t.get("col-manage"))}
                    </button>
                    </div>
                </header>
                <div class="wm-main__body">
                    {
                        let name = name.clone();
                        move || {
                        if turns.get().is_empty() {
                            return view! {
                                <div class="wm-empty">
                                    <span class="wm-empty__icon" inner_html=icon_svg(Icon::Owl, 32)></span>
                                    <h2 class="wm-empty__title">{move || t.with(|t| t.get("ask-empty-title"))}</h2>
                                    <p class="wm-empty__text">{move || t.with(|t| t.get("ask-empty-body"))}</p>
                                </div>
                            }.into_any();
                        }
                        let name = name.clone();
                        view! {
                            <div class="wm-thread">
                                {turns.get().into_iter().enumerate().map(|(turn_ix, turn)| {
                                    let name = name.clone();
                                    view! {
                                        <div class="wm-question" id=format!("turn-{turn_ix}")>{turn.question.clone()}</div>
                                        {match turn.outcome {
                                            Outcome::Pending => view! {
                                                <crate::thinking::ThinkingCard
                                                    progress=progress
                                                    draft=Signal::derive(move || crate::answer::visible_draft(&stream_text.get()))
                                                    t=t
                                                    on_stop=stop
                                                    on_models=on_models />
                                            }.into_any(),
                                            Outcome::Answer(a) => view! {
                                                <AnswerView answer=a collection=name searched=searched set_selected=set_selected panel=panel turn_ix=turn_ix focus=focus t=t on_compare=on_compare on_reword=on_reword question=turn.question.clone() />
                                            }.into_any(),
                                            Outcome::Failed(e) => {
                                                let (missing, oom) = (e.code == ErrorCode::ModelMissing, e.code == ErrorCode::ModelOom);
                                                let (title, body) = match e.code {
                                                    ErrorCode::ModelMissing => ("error-model-missing-title", "error-model-missing-body"),
                                                    ErrorCode::ModelOom => ("ask-error-generic", "error-out-of-memory"),
                                                    _ => ("ask-error-generic", "ask-error-generic"),
                                                };
                                                view! {
                                                    <div class="wm-banner wm-banner--danger" role="alert">
                                                        <span class="wm-icon" inner_html=icon_svg(Icon::AlertTriangle, 20)></span>
                                                        <div class="wm-banner__body">
                                                            <div class="wm-banner__title">{move || t.with(|t| t.get(title))}</div>
                                                            {(title != body).then(|| view! { <div>{move || t.with(|t| t.get(body))}</div> })}
                                                            <div class="wm-btn-group" style="margin-top: var(--wm-space-3)">
                                                                {if missing {
                                                                    view! { <button type="button" class="wm-btn wm-btn--primary" on:click=move |_| on_models.run(())>{t.with(|t| t.get("error-go-models"))}</button> }.into_any()
                                                                } else {
                                                                    let q = turn.question.clone();
                                                                    view! {
                                                                        <button type="button" class="wm-btn wm-btn--primary" on:click=move |_| retry.run(q.clone())>{t.with(|t| t.get("error-retry"))}</button>
                                                                        {oom.then(|| view! { <button type="button" class="wm-btn" on:click=move |_| on_models.run(())>{t.with(|t| t.get("error-smaller"))}</button> })}
                                                                    }.into_any()
                                                                }}
                                                            </div>
                                                        </div>
                                                    </div>
                                                }.into_any()
                                            }
                                        }}
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }}
                </div>
                <form class="wm-composer" style="margin-bottom: var(--wm-space-6)"
                    on:submit=move |ev| { ev.prevent_default(); submit2(); }>
                    <label for="ask" class="wm-sr-only">{
                        let n = name.clone();
                        move || t.with(|t| tr(t, "ask-placeholder", &[("collection", &n)]))
                    }</label>
                    <textarea id="ask" rows="1"
                        placeholder={
                            let n = name.clone();
                            move || t.with(|t| tr(t, "ask-placeholder", &[("collection", &n)]))
                        }
                        prop:value=text
                        on:input=move |ev| set_text.set(event_target_value(&ev))
                        on:keydown=move |ev| {
                            if ev.key() == "Escape" && busy.get_untracked() {
                                ev.prevent_default();
                                stop.run(());
                            }
                            if ev.key() == "Enter" && !ev.shift_key() {
                                ev.prevent_default();
                                submit();
                            }
                        }></textarea>
                    {move || if busy.get() {
                        view! {
                            <button type="button" class="wm-btn wm-btn--lg" on:click=move |_| stop.run(())>
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Stop, 18)></span>
                                {t.with(|t| t.get("ask-stop"))}
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <button type="submit" class="wm-btn wm-btn--primary wm-btn--lg">
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Send, 18)></span>
                                {t.with(|t| t.get("ask-send"))}
                            </button>
                        }.into_any()
                    }}
                </form>
            </section>
            <aside class="wm-panel" aria-label=move || t.with(|t| t.get("panel-aria"))>
                <div class="wm-tabs" role="tablist" aria-label=move || t.with(|t| t.get("panel-aria")) style="margin: -4px 0 0">
                    <button type="button" class="wm-tab" role="tab" id="tab-sources" aria-controls="panel-sources"
                        aria-selected=move || (panel.get() == Panel::Sources).to_string() style="min-height: 44px"
                        on:click=move |_| panel.set(Panel::Sources)>
                        {move || t.with(|t| t.get(if turns.with(|v| v.is_empty()) { "panel-glance" } else { "sources-title" }))}
                    </button>
                    <button type="button" class="wm-tab" role="tab" id="tab-history" aria-controls="panel-history"
                        aria-selected=move || (panel.get() == Panel::History).to_string()
                        style="min-height: 44px; display: inline-flex; align-items: center; gap: var(--wm-space-2)"
                        on:click=move |_| { panel.set(Panel::History); reload_threads(); }>
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::History, 16)></span>
                        {move || t.with(|t| t.get("nav-history"))}
                    </button>
                </div>
                {move || match panel.get() {
                    Panel::Sources => view! {
                        <div role="tabpanel" id="panel-sources" aria-labelledby="tab-sources" style="display: flex; flex-direction: column; gap: var(--wm-space-4)">
                            {move || match latest_sources() {
                                Some(cards) => view! { <Sources cards=cards selected=selected set_selected=set_selected viewing=viewing t=t /> }.into_any(),
                                None if busy.get() => view! {
                                    <p class="wm-text-small" style="margin: 0; color: var(--wm-text-secondary)">{move || t.with(|t| t.get("ask-finding"))}</p>
                                    {(0..3).map(|_| view! {
                                        <div class="wm-source">
                                            <div class="wm-skeleton" style="height: 14px; width: 70%"></div>
                                            <div class="wm-skeleton" style="height: 10px; width: 40%; margin-top: 6px"></div>
                                            <div class="wm-skeleton" style="height: 10px; width: 95%; margin-top: 10px"></div>
                                            <div class="wm-skeleton" style="height: 10px; width: 80%; margin-top: 4px"></div>
                                        </div>
                                    }).collect_view()}
                                }.into_any(),
                                None => view! { <Glance stats=glance_stats.get_value() t=t on_manage=on_manage /> }.into_any(),
                            }}
                        </div>
                    }.into_any(),
                    Panel::History => view! {
                        <div role="tabpanel" id="panel-history" aria-labelledby="tab-history" style="display: flex; flex-direction: column; gap: var(--wm-space-3)">
                            <div class="wm-search">
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Search, 16)></span>
                                <label for="hist-filter" class="wm-sr-only">{move || t.with(|t| t.get("hist-filter-label"))}</label>
                                <input id="hist-filter" class="wm-input" type="search" placeholder=move || t.with(|t| t.get("hist-filter-ph"))
                                    prop:value=move || hist_filter.get()
                                    on:input=move |ev| hist_filter.set(event_target_value(&ev)) />
                            </div>
                            <ul style="list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px">
                                {move || {
                                    let q = hist_filter.get().to_lowercase();
                                    let locale = t.with(|t| t.locale().html_lang().to_owned());
                                    threads.get().into_iter().filter(|th| q.is_empty() || th.title.to_lowercase().contains(&q)).map(|th| {
                                        let current = thread.get().as_deref() == Some(th.id.as_str());
                                        let tid = th.id.clone();
                                        let when = match crate::history::days_ago(th.created_at) {
                                            0 => t.with(|t| tr(t, "hist-today-at", &[("time", &crate::history::clock(th.created_at, false, &locale))])),
                                            1 => t.with(|t| t.get("hist-yesterday")),
                                            _ => crate::history::short_date(th.created_at, &locale),
                                        };
                                        let what = if th.not_found {
                                            t.with(|t| t.get("hist-not-found"))
                                        } else {
                                            t.with(|t| tr(t, "hist-sources-n", &[("n", &th.citations.to_string())]))
                                        };
                                        view! {
                                            <li><a href="#" aria-current=current.then_some("true")
                                                style=format!("display: flex; flex-direction: column; gap: 2px; padding: var(--wm-space-3); border-radius: var(--wm-radius-md); text-decoration: none; color: var(--wm-text-primary); {}", if current { "background: var(--wm-accent-soft)" } else { "" })
                                                on:click=move |ev| { ev.prevent_default(); load_thread(tid.clone()); }>
                                                <span style=format!("font-weight: {}", if current { 600 } else { 500 })>{th.title.clone()}</span>
                                                <span class="wm-text-caption" style="color: var(--wm-text-muted)">{format!("{when} · {what}")}</span>
                                            </a></li>
                                        }
                                    }).collect_view()
                                }}
                            </ul>
                            {move || threads.with(|l| l.is_empty()).then(|| view! { <p class="wm-text-small" style="margin: 0; color: var(--wm-text-muted)">{t.with(|t| t.get("hist-none"))}</p> })}
                            <a href="#" class="wm-text-small" style="font-weight: 500" on:click=move |ev| { ev.prevent_default(); on_history.run(()); }>
                                {move || t.with(|t| t.get("hist-all"))}
                            </a>
                        </div>
                    }.into_any(),
                }}
            </aside>
        </div>
    }
}

/// A made-up answer for browser review (`?demo=1`). Never used inside the app.
fn demo_answer(question: &str) -> serde_json::Value {
    if question.to_lowercase().contains("ceo") {
        return json!({ "thread_id": "demo", "message_id": "m", "status": "not_found", "text": "",
            "citations": [], "removed_sentences": 0, "model_id": null, "latency_ms": 0 });
    }
    if question.to_lowercase().contains("release") {
        let table = "| Release | Theme | Headline items |\n| --- | --- | --- |\n| 0.3.8 | Make long audio safe and measured | Flat memory (A1), a quality gate (A2), the D4 rule for every language (A3) |\n| 0.3.9 | Faster and cleaner audio | GPU Whisper on Windows and Linux (B1), echo removal from the mic (B2), compact masters (B3) |\n| 0.4.0 | Meetings, live | Live transcript as Preview (C1), one-app audio capture (C2) |\n\nOne theme per release keeps each regression run small.";
        let start = table.find("| 0.3.9").unwrap_or(0);
        let end = table[start..].find('\n').map_or(table.len(), |n| start + n);
        let (cs, ce) = (table[..start].chars().count(), table[..end].chars().count());
        return json!({ "thread_id": "demo", "message_id": "m", "status": "complete",
            "text": "Release 0.3.9 is themed around faster and cleaner audio [1].", "removed_sentences": 0, "model_id": "demo", "latency_ms": 0,
            "citations": [ { "n": 1, "passage_id": "p1", "path": "/docs/audio-roadmap-0.3.8-0.4.0.md", "file_name": "audio-roadmap-0.3.8-0.4.0.md",
              "page": null, "section": "2. Proposal at a glance", "text": table, "span_start": cs, "span_end": ce, "verified": true, "file_changed": false } ] });
    }
    let text = "Full-time employees receive 25 days of paid annual leave per year [1]. Unused days up to five carry over into the next year [2].";
    json!({ "thread_id": "demo", "message_id": "m", "status": "complete", "text": text, "removed_sentences": 0,
        "model_id": "demo", "latency_ms": 0, "citations": [
        { "n": 1, "passage_id": "p1", "path": "/docs/handbook.pdf", "file_name": "handbook.pdf", "page": 12,
          "section": null, "text": "3.2 Leave. Full-time employees receive 25 days of paid annual leave per year, in addition to public holidays.",
          "span_start": 11, "span_end": 77, "verified": true, "file_changed": false },
        { "n": 2, "passage_id": "p2", "path": "/docs/handbook.pdf", "file_name": "handbook.pdf", "page": 13,
          "section": null, "text": "Up to five unused days may be carried over into the following calendar year.",
          "span_start": 0, "span_end": 76, "verified": true, "file_changed": false } ] })
}
