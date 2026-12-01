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

/// One exchange on screen.
#[derive(Clone, PartialEq)]
struct Turn {
    question: String,
    outcome: Outcome,
}

#[derive(Clone, PartialEq)]
enum Outcome {
    Pending,
    Answer(Answer),
    Failed(AppError),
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

#[component]
fn Sources(
    cards: Vec<SourceCard>,
    selected: ReadSignal<Option<u32>>,
    set_selected: WriteSignal<Option<u32>>,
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
                        } else {
                            view! { <p class="wm-source__excerpt">{before}<mark>{cited}</mark>{after}</p> }.into_any()
                        }}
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
    t: Memo<Strings>,
) -> impl IntoView {
    if answer.status != "complete" || answer.citations.is_empty() {
        // Cited or silent: no citations means "not found", never a guess.
        return view! {
            <article class="wm-answer wm-answer--not-found">
                <h2 class="wm-text-heading">{move || t.with(|t| t.get("ask-not-found-title"))}</h2>
                <p>{move || t.with(|t| tr(t, "ask-not-found-body", &[("collection", &collection)]))}</p>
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
                                on:click=move |_| set_selected.set(Some(n))>{n}</a>
                        }.into_any(),
                    }).collect_view()}
                </p>
            </div>
            <div class="wm-answer__meta">
                {move || t.with(|t| {
                    let mut a = FluentArgs::new();
                    a.set("count", searched as i64);
                    t.get_args("ask-searched", Some(&a))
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
    /// Resume this conversation (from History) instead of starting a new one.
    open_thread: Option<String>,
) -> impl IntoView {
    let (turns, set_turns) = signal(Vec::<Turn>::new());
    let (thread, set_thread) = signal(None::<String>);
    let (text, set_text) = signal(String::new());
    let (selected, set_selected) = signal(None::<u32>);
    let busy = Memo::new(move |_| {
        turns
            .get()
            .last()
            .is_some_and(|t| t.outcome == Outcome::Pending)
    });
    let name = collection.name.clone();
    let searched = collection.stats.files;
    let id = collection.id.clone();

    if let Some(tid) = open_thread.filter(|_| core::available()) {
        spawn_local(async move {
            let Ok(v) = core::action("thread_get", json!({ "id": tid })).await else {
                return;
            };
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
            set_thread.set(Some(th.summary.id));
            set_turns.set(loaded);
        });
    }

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
            spawn_local(async move {
                let res = if core::available() {
                    core::action(
                        "ask",
                        json!({ "collection": id, "question": q, "thread": th }),
                    )
                    .await
                } else {
                    // `?demo=1` in a plain browser: a canned answer so the screen can be reviewed.
                    Ok(demo_answer(&q))
                }
                .and_then(|v| {
                    serde_json::from_value::<Answer>(v)
                        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))
                });
                let outcome = match res {
                    Ok(a) => {
                        set_thread.set(Some(a.thread_id.clone()));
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
            });
        }
    };
    let submit2 = submit.clone();

    // The sources panel follows the newest answer that has any.
    let latest_sources = move || {
        turns.get().iter().rev().find_map(|t| match &t.outcome {
            Outcome::Answer(a) if !a.citations.is_empty() => Some(a.citations.clone()),
            _ => None,
        })
    };

    view! {
        <div style="display: flex; flex: 1; min-height: 0">
            <section style="flex: 1; min-width: 0; display: flex; flex-direction: column">
                <header class="wm-main__header">
                    <h1 class="wm-text-title">{name.clone()}</h1>
                    <span class="wm-badge wm-badge--accent">{move || t.with(|t| t.get("ask-strict-on"))}</span>
                    <button type="button" class="wm-btn wm-btn--sm" style="margin-left: auto" on:click=move |_| on_manage.run(())>
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Folder, 16)></span>
                        {move || t.with(|t| t.get("col-manage"))}
                    </button>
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
                                {turns.get().into_iter().map(|turn| {
                                    let name = name.clone();
                                    view! {
                                        <div class="wm-question">{turn.question.clone()}</div>
                                        {match turn.outcome {
                                            Outcome::Pending => view! {
                                                <article class="wm-answer" aria-busy="true" aria-live="polite">
                                                    <div class="wm-answer__body">{move || t.with(|t| t.get("ask-thinking"))}</div>
                                                </article>
                                            }.into_any(),
                                            Outcome::Answer(a) => view! {
                                                <AnswerView answer=a collection=name searched=searched set_selected=set_selected t=t />
                                            }.into_any(),
                                            Outcome::Failed(e) => {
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
                <form class="wm-composer" style="margin: 0 var(--wm-space-8) var(--wm-space-6)"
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
                            if ev.key() == "Enter" && !ev.shift_key() {
                                ev.prevent_default();
                                submit();
                            }
                        }></textarea>
                    <button type="submit" class="wm-btn wm-btn--primary wm-btn--lg"
                        aria-busy=move || busy.get().to_string() disabled=move || busy.get()>
                        <span class="wm-icon" inner_html=icon_svg(Icon::Send, 18)></span>
                        {move || t.with(|t| t.get("ask-send"))}
                    </button>
                </form>
            </section>
            <aside class="wm-panel" aria-label=move || t.with(|t| t.get("sources-title"))>
                <h2 class="wm-text-heading">{move || t.with(|t| t.get("sources-title"))}</h2>
                {move || match latest_sources() {
                    Some(cards) => view! { <Sources cards=cards selected=selected set_selected=set_selected t=t /> }.into_any(),
                    None => view! { <p class="wm-field__hint">{move || t.with(|t| t.get("ask-sources-empty"))}</p> }.into_any(),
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
    let text = "Full-time employees receive 25 days of paid annual leave per year [1]. Unused days up to five carry over into the next year [2].";
    json!({ "thread_id": "demo", "message_id": "m", "status": "complete", "text": text, "removed_sentences": 0,
        "model_id": "demo", "latency_ms": 0, "citations": [
        { "n": 1, "passage_id": "p1", "path": "/docs/handbook.pdf", "file_name": "handbook.pdf", "page": 12,
          "section": null, "text": "3.2 Leave. Full-time employees receive 25 days of paid annual leave per year, in addition to public holidays.",
          "span_start": 13, "span_end": 78, "verified": true, "file_changed": false },
        { "n": 2, "passage_id": "p2", "path": "/docs/handbook.pdf", "file_name": "handbook.pdf", "page": 13,
          "section": null, "text": "Up to five unused days may be carried over into the following calendar year.",
          "span_start": 0, "span_end": 76, "verified": true, "file_changed": false } ] })
}
