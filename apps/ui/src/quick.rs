//! Quick ask (FR-SET-03, the "QuickAsk" artboard): the small window the global shortcut opens over any app.
//! It is the same app in its own window (`?window=quick`): pick a collection, ask, read the cited answer and
//! its first sources, and jump to the full window for the rest. Esc closes it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use leptos::html::Textarea;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::{locale_from_env, Strings};
use wm_types::{Answer, AppError, Collection, ErrorCode, Locale, Settings, Theme};

use crate::answer::{excerpt, segments, visible_draft, Seg};
use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};
use crate::{apply_to_page, query, Store, OWL};

const STORE_KEY: &str = "wm-quick-collection";

#[derive(Clone, PartialEq)]
enum Result {
    None,
    Pending,
    Done(Box<Answer>),
    Failed(AppError),
}

fn remembered() -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(STORE_KEY)
        .ok()?
}

fn remember(id: &str) {
    if let Some(Ok(Some(s))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = s.set_item(STORE_KEY, id);
    }
}

fn demo_collections() -> Vec<Collection> {
    ["Contracts 2026", "HR policies"]
        .iter()
        .enumerate()
        .map(|(i, n)| Collection {
            id: format!("demo{i}"),
            name: (*n).into(),
            created_at: 0,
            updated_at: 0,
            strict_citations: true,
            stats: wm_types::CollectionStats {
                files: 46,
                ..Default::default()
            },
        })
        .collect()
}

#[component]
pub fn QuickRoot() -> impl IntoView {
    // The page chrome: transparent so the window's own rounded card shows.
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = root.set_attribute("class", "wm-quick");
    }
    let initial = Settings {
        locale: query("lang")
            .map(|l| Locale::from_tag(&l))
            .unwrap_or_else(locale_from_env),
        theme: match query("theme").as_deref() {
            Some("light") => Theme::Light,
            Some("dark") => Theme::Dark,
            _ => Theme::System,
        },
        ..Settings::default()
    };
    let store = Store {
        settings: RwSignal::new(initial),
    };
    if core::available() {
        spawn_local(async move {
            if let Ok(v) = core::action("settings_get", Value::Null).await {
                if let Ok(s) = serde_json::from_value::<Settings>(v) {
                    store.settings.set(s);
                }
            }
        });
    }
    Effect::new(move |_| apply_to_page(&store.settings.get()));
    let t = Memo::new(move |_| Strings::new(store.settings.with(|s| s.locale)));

    let collections = RwSignal::new(Vec::<Collection>::new());
    let current = RwSignal::new(None::<String>);
    let load = move || {
        if !core::available() {
            if query("demo").is_some() {
                let l = demo_collections();
                current.set(l.first().map(|c| c.id.clone()));
                collections.set(l);
            }
            return;
        }
        spawn_local(async move {
            if let Ok(v) = core::action("collection_list", Value::Null).await {
                if let Ok(l) = serde_json::from_value::<Vec<Collection>>(v) {
                    let keep = current
                        .get_untracked()
                        .filter(|c| l.iter().any(|x| &x.id == c));
                    let pick = keep
                        .or_else(|| remembered().filter(|c| l.iter().any(|x| &x.id == c)))
                        .or_else(|| l.first().map(|c| c.id.clone()));
                    current.set(pick);
                    collections.set(l);
                }
            }
        });
    };
    load();
    // Opened again later (the shortcut): the collections may have changed meanwhile.
    window_event_listener(leptos::ev::focus, move |_| load());

    view! { {move || view! { <Quick store=store t=t collections=collections current=current /> }} }
}

#[component]
fn Quick(
    store: Store,
    t: Memo<Strings>,
    collections: RwSignal<Vec<Collection>>,
    current: RwSignal<Option<String>>,
) -> impl IntoView {
    let _ = store;
    let result = RwSignal::new(Result::None);
    let question = RwSignal::new(String::new());
    let draft = RwSignal::new(String::new());
    let verifying = RwSignal::new(false);
    let request = RwSignal::new(None::<String>);
    let switching = RwSignal::new(false);
    let recent = RwSignal::new(Vec::<String>::new());
    let input = NodeRef::<Textarea>::new();
    let text = RwSignal::new(String::new());

    let alive = Arc::new(AtomicBool::new(true));
    {
        let live = alive.clone();
        core::listen_ask_progress(move |req, kind, data| {
            if !live.load(Ordering::Relaxed)
                || request.get_untracked().as_deref() != Some(req.as_str())
            {
                return;
            }
            match kind.as_str() {
                "piece" => draft.update(|d| d.push_str(&data)),
                "phase" if data.contains("\"verifying\"") => verifying.set(true),
                _ => {}
            }
        });
        on_cleanup(move || alive.store(false, Ordering::Relaxed));
    }

    let coll = move || {
        collections.with(|l| {
            l.iter()
                .find(|c| Some(&c.id) == current.get().as_ref())
                .cloned()
        })
    };
    let focus_input = move || {
        if let Some(el) = input.get_untracked() {
            let _ = el.focus();
        }
    };
    // The window comes back: reset to a clean ask box and focus it.
    window_event_listener(leptos::ev::focus, move |_| focus_input());
    window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            spawn_local(async move {
                let _ = core::command("hide_quick", Value::Null).await;
            });
        }
    });

    // This collection's last questions double as suggestions ("Try asking").
    Effect::new(move |_| {
        let Some(c) = current.get() else { return };
        if !core::available() {
            if query("demo").is_some() {
                recent.set(vec![
                    "Which contracts renew automatically in 2027?".into(),
                    "List every payment term longer than 45 days".into(),
                    "Who can end the Acme agreement, and how?".into(),
                ]);
            }
            return;
        }
        spawn_local(async move {
            if let Ok(v) = core::action("thread_list", json!({ "collection": c, "limit": 3 })).await
            {
                if let Ok(l) = serde_json::from_value::<Vec<wm_types::ThreadSummary>>(v) {
                    recent.set(l.into_iter().map(|th| th.title).collect());
                }
            }
        });
    });

    let ask = move |q: String| {
        let q = q.trim().to_owned();
        let Some(c) = coll() else { return };
        if q.is_empty() || result.get_untracked() == Result::Pending {
            return;
        }
        question.set(q.clone());
        text.set(String::new());
        draft.set(String::new());
        verifying.set(false);
        result.set(Result::Pending);
        let req = format!("qk{}", js_sys::Date::now() as u64);
        request.set(Some(req.clone()));
        spawn_local(async move {
            let res = if core::available() {
                core::ask_stream(&req, &c.id, &q, None, None).await
            } else {
                core::sleep(800).await;
                Ok(json!({ "thread_id": "demo", "message_id": "m", "status": "complete",
                    "text": "Two contracts leave liability uncapped. The Acme supply agreement removes the cap for data-protection losses [1]. The Northwind SaaS terms lost their only cap when the 2025 amendment deleted clause 12.4 [2][3].",
                    "removed_sentences": 0, "model_id": "demo", "latency_ms": 6200, "citations": [
                    { "n": 1, "passage_id": "p1", "path": "/d/Acme_Supply_2024.pdf", "file_name": "Acme_Supply_2024.pdf", "page": 14, "section": "Section 9.2",
                      "text": "…the limits in clause 9.1 shall not apply to losses arising from a breach of the data protection obligations.", "span_start": 38, "span_end": 105, "verified": true, "file_changed": false },
                    { "n": 2, "passage_id": "p2", "path": "/d/Northwind_SaaS_Terms.docx", "file_name": "Northwind_SaaS_Terms.docx", "page": 9, "section": null,
                      "text": "…total liability shall not exceed the fees paid in the 12 months before the claim.", "span_start": 17, "span_end": 80, "verified": true, "file_changed": false },
                    { "n": 3, "passage_id": "p3", "path": "/d/Northwind_Amendment_2025.pdf", "file_name": "Northwind_Amendment_2025.pdf", "page": 2, "section": null,
                      "text": "Clause 12.4 is deleted in its entirety with effect from 1 March 2025.", "span_start": 0, "span_end": 40, "verified": true, "file_changed": false } ] }))
            }
            .and_then(|v| {
                serde_json::from_value::<Answer>(v).map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))
            });
            result.set(match res {
                Ok(a) => Result::Done(Box::new(a)),
                Err(e) => Result::Failed(e),
            });
        });
    };
    let retry = move |_| ask(question.get_untracked());
    let open_main = move |view: Option<&'static str>, thread: Option<String>| {
        spawn_local(async move {
            let _ = core::command(
                "open_main",
                json!({ "view": view, "collection": current.get_untracked(), "thread": thread }),
            )
            .await;
        });
    };

    view! {
        <section role="dialog" aria-modal="false" aria-label=move || t.with(|t| t.get("qk-window"))
            style="width: 100vw; height: 100vh; box-sizing: border-box; display: flex; flex-direction: column; background: var(--wm-bg-surface); border: 1px solid var(--wm-border-default); border-radius: var(--wm-radius-xl); overflow: hidden; font-size: 15px; line-height: 22px">
            <header style="display: flex; align-items: center; gap: var(--wm-space-2); padding: var(--wm-space-3) var(--wm-space-3) var(--wm-space-2) var(--wm-space-4); position: relative">
                <span class="wm-sidebar__mark" aria-hidden="true" inner_html=OWL></span>
                <button type="button" class="wm-btn wm-btn--ghost" aria-haspopup="listbox" aria-expanded=move || switching.get().to_string()
                    aria-label=move || coll().map(|c| t.with(|t| tr(t, "qk-switch", &[("name", &c.name)]))).unwrap_or_default()
                    style="min-width: 0; flex: 0 1 auto; padding: 0 var(--wm-space-3); gap: var(--wm-space-2); font-weight: 700"
                    on:click=move |_| switching.update(|v| *v = !*v)>
                    <span style="min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{move || coll().map(|c| c.name).unwrap_or_default()}</span>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ChevronDown, 16)></span>
                </button>
                <span style="flex: 1 1 auto"></span>
                <button type="button" class="wm-btn wm-btn--ghost" aria-label=move || t.with(|t| t.get("qk-close"))
                    on:click=move |_| { spawn_local(async move { let _ = core::command("hide_quick", Value::Null).await; }); }>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::X, 18)></span>
                </button>
                <Show when=move || switching.get()>
                    <div class="wm-menu" role="listbox" style="position: absolute; left: 3rem; top: 100%; z-index: 20">
                        {move || collections.get().into_iter().map(|c| {
                            let id = c.id.clone();
                            view! { <button type="button" role="option" class="wm-menu__item" aria-selected=(Some(&c.id) == current.get_untracked().as_ref()).to_string()
                                on:click=move |_| { remember(&id); current.set(Some(id.clone())); result.set(Result::None); switching.set(false); focus_input(); }>
                                {c.name.clone()}
                            </button> }
                        }).collect_view()}
                    </div>
                </Show>
            </header>
            <div style="padding: 0 var(--wm-space-4)">
                <form class="wm-composer" style="max-width: none; padding: var(--wm-space-1) var(--wm-space-1) var(--wm-space-1) var(--wm-space-4); border-radius: var(--wm-radius-lg); border-color: var(--wm-accent); outline: 2px solid var(--wm-accent); outline-offset: -1px"
                    on:submit=move |ev| { ev.prevent_default(); ask(text.get_untracked()); }>
                    <label for="qa-ask" class="wm-sr-only">{move || coll().map(|c| t.with(|t| tr(t, "ask-placeholder", &[("collection", &c.name)]))).unwrap_or_default()}</label>
                    <textarea id="qa-ask" node_ref=input rows="1" autofocus style="padding: var(--wm-space-2) 0"
                        placeholder=move || coll().map(|c| t.with(|t| tr(t, "ask-placeholder", &[("collection", &c.name)]))).unwrap_or_else(|| t.with(|t| t.get("qk-no-collection")))
                        prop:value=move || text.get()
                        on:input=move |ev| text.set(event_target_value(&ev))
                        on:keydown=move |ev| if ev.key() == "Enter" && !ev.shift_key() { ev.prevent_default(); ask(text.get_untracked()); }></textarea>
                    {move || if result.get() == Result::Pending {
                        view! { <button type="button" class="wm-btn" aria-label=move || t.with(|t| t.get("ask-stop"))
                            on:click=move |_| { if let Some(r) = request.get_untracked() { spawn_local(async move { core::ask_cancel(&r).await; }); } }>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Stop, 18)></span></button> }.into_any()
                    } else {
                        view! { <button type="submit" class="wm-btn wm-btn--primary" aria-label=move || t.with(|t| t.get("ask-send")) disabled=move || coll().is_none()>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Send, 18)></span></button> }.into_any()
                    }}
                </form>
                <p style="margin: var(--wm-space-2) 2px 0; display: flex; flex-wrap: wrap; align-items: center; gap: var(--wm-space-2); color: var(--wm-text-muted)">
                    <span class="wm-kbd" aria-label="Option Space">"⌥ Space"</span>{move || t.with(|t| t.get("qk-hint-open"))}
                    <span class="wm-kbd">"Esc"</span>{move || t.with(|t| t.get("qk-hint-close"))}
                </p>
            </div>
            <section aria-label=move || t.with(|t| t.get("qk-answer")) aria-live="polite" aria-busy=move || (result.get() == Result::Pending).to_string()
                style="flex: 1 1 auto; min-height: 0; overflow-y: auto; padding: var(--wm-space-3) var(--wm-space-4); display: flex; flex-direction: column; gap: var(--wm-space-3)">
                {move || match result.get() {
                    Result::None => {
                        let name = coll().map(|c| c.name).unwrap_or_default();
                        let items = recent.get();
                        view! {
                            <div style="display: flex; flex-direction: column; gap: var(--wm-space-3); padding-top: var(--wm-space-1)">
                                <div style="display: flex; align-items: center; gap: var(--wm-space-3)">
                                    <div style="flex: none; width: 4rem; height: 4rem; border-radius: var(--wm-radius-full); background: var(--wm-sun-soft); display: grid; place-items: center">
                                        <span class="wm-owl-fit" style="width: 2.5rem; height: 2.5rem; display: block" aria-hidden="true" inner_html=OWL></span>
                                    </div>
                                    <h2 class="wm-text-heading" style="margin: 0">{t.with(|t| tr(t, "qk-empty-title", &[("collection", &name)]))}</h2>
                                </div>
                                <div class="wm-tip"><span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Info, 18)></span><div>{t.with(|t| t.get("qk-tip"))}</div></div>
                                {(!items.is_empty()).then(|| view! {
                                    <h3 class="wm-text-label" style="margin: var(--wm-space-1) 0 0; color: var(--wm-text-secondary)">{t.with(|t| t.get("qk-try"))}</h3>
                                    <div style="display: flex; flex-direction: column; gap: var(--wm-space-2)">
                                        {items.into_iter().map(|q| { let q2 = q.clone(); view! {
                                            <button type="button" class="wm-btn" style="justify-content: flex-start; text-align: left; white-space: normal; padding: var(--wm-space-3) var(--wm-space-4)"
                                                on:click=move |_| ask(q2.clone())>
                                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Message, 18)></span><span>{q}</span>
                                            </button> } }).collect_view()}
                                    </div>
                                })}
                            </div>
                        }.into_any()
                    }
                    Result::Pending => view! {
                        <div class="wm-question" style="max-width: 92%">{question.get()}</div>
                        <article class="wm-answer" aria-busy="true">
                            {move || { let d = visible_draft(&draft.get()); (!d.is_empty()).then(|| view! { <div class="wm-answer__body"><p>{d}</p></div> }) }}
                            <div class="wm-answer__meta" style="display: flex; align-items: center; gap: var(--wm-space-3)">
                                <span class="wm-owl-thinking" aria-hidden="true" inner_html=OWL></span>
                                <span>{move || t.with(|t| t.get(if verifying.get() { "ask-checking" } else { "ask-thinking" }))}</span>
                            </div>
                        </article>
                    }.into_any(),
                    Result::Failed(e) => {
                        let nomodel = e.code == ErrorCode::ModelMissing;
                        view! {
                            <div class="wm-question" style="max-width: 92%">{question.get()}</div>
                            <div class="wm-banner wm-banner--danger" role="alert">
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::AlertTriangle, 20)></span>
                                <div class="wm-banner__body" style="display: flex; flex-direction: column; gap: var(--wm-space-3); align-items: flex-start">
                                    <div><div class="wm-banner__title">{t.with(|t| t.get(if nomodel { "error-model-missing-title" } else { "ask-error-generic" }))}</div>
                                        {t.with(|t| t.get(if nomodel { "error-model-missing-body" } else if e.code == ErrorCode::ModelOom { "error-out-of-memory" } else { "ask-error-generic" }))}</div>
                                    <div class="wm-btn-group">
                                        {if nomodel {
                                            view! { <button type="button" class="wm-btn wm-btn--primary" on:click=move |_| open_main(Some("models"), None)>{t.with(|t| t.get("nav-models"))}</button> }.into_any()
                                        } else {
                                            view! {
                                                <button type="button" class="wm-btn wm-btn--primary" on:click=retry>{t.with(|t| t.get("qk-retry"))}</button>
                                                <button type="button" class="wm-btn" on:click=move |_| open_main(Some("models"), None)>{t.with(|t| t.get("qk-smaller"))}</button>
                                            }.into_any()
                                        }}
                                    </div>
                                </div>
                            </div>
                        }.into_any()
                    }
                    Result::Done(a) => {
                        let a = *a;
                        let name = coll().map(|c| c.name).unwrap_or_default();
                        let ids = a.thread_id.clone();
                        if a.status == "not_found" || a.citations.is_empty() && a.status != "stopped" {
                            return view! {
                                <div class="wm-question" style="max-width: 92%">{question.get()}</div>
                                <article class="wm-answer wm-answer--not-found">
                                    <div style="display: flex; gap: var(--wm-space-3); align-items: center"><span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Search, 20)></span>
                                        <p class="wm-text-subheading" style="margin: 0">{t.with(|t| t.get("ask-not-found-title"))}</p></div>
                                    <p style="color: var(--wm-text-secondary)">{t.with(|t| tr(t, "ask-not-found-body", &[("collection", &name)]))}</p>
                                    <div class="wm-btn-group"><button type="button" class="wm-btn" on:click=move |_| { text.set(question.get_untracked()); focus_input(); }>{t.with(|t| t.get("qk-reword"))}</button></div>
                                </article>
                            }.into_any();
                        }
                        let n = a.citations.len();
                        let shown: Vec<_> = a.citations.iter().take(3).cloned().collect();
                        let secs = format!("{:.1} s", a.latency_ms as f64 / 1000.0);
                        let files = collections.with(|l| l.iter().find(|c| Some(&c.id) == current.get().as_ref()).map(|c| c.stats.files).unwrap_or(0));
                        view! {
                            <div class="wm-question" style="max-width: 92%">{question.get()}</div>
                            <article class="wm-answer">
                                <div class="wm-answer__body"><p>
                                    {segments(&a.text).into_iter().map(|s| match s {
                                        Seg::Text(x) => view! { {x} }.into_any(),
                                        Seg::Cite(n) => view! { <span class="wm-citation">{n}</span> }.into_any(),
                                    }).collect_view()}
                                </p></div>
                                <div class="wm-answer__meta">
                                    <span>{t.with(|t| tr(t, "ask-searched", &[("count", &files.to_string())]))}</span><span>{secs}</span>
                                </div>
                            </article>
                            <div style="display: flex; align-items: baseline; justify-content: space-between; gap: var(--wm-space-2); margin-top: var(--wm-space-1)">
                                <h2 class="wm-text-label" style="margin: 0">{t.with(|t| t.get("qk-sources"))}</h2>
                                <a href="#" style="font-weight: 600; display: inline-flex; align-items: center" on:click=move |ev| { ev.prevent_default(); open_main(None, Some(ids.clone())); }>
                                    {t.with(|t| tr(t, "qk-show-all", &[("n", &n.to_string())]))}
                                </a>
                            </div>
                            {shown.into_iter().map(|c| {
                                let (before, cited, after) = excerpt(&c.text, c.span_start, c.span_end);
                                let loc = match (c.page, c.section.clone()) {
                                    (Some(p), Some(s)) => format!("{} · {s}", t.with(|t| tr(t, "source-page", &[("page", &p.to_string())]))),
                                    (Some(p), None) => t.with(|t| tr(t, "source-page", &[("page", &p.to_string())])),
                                    (None, Some(s)) => s,
                                    _ => String::new(),
                                };
                                let loc = t.with(|t| crate::ask::with_scan(loc, c.recognised, t));
                                view! { <div class="wm-source">
                                    <div class="wm-source__head"><span class="wm-citation">{c.n}</span><span style="min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{c.file_name.clone()}</span></div>
                                    <div class="wm-source__loc">{loc}</div>
                                    <p class="wm-source__excerpt">{before}<mark>{cited}</mark>{after}</p>
                                </div> }
                            }).collect_view()}
                        }.into_any()
                    }
                }}
            </section>
        </section>
    }
}
