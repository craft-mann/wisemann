//! The History screen (spec 03, FR-HIS-01..03): past questions grouped by day, searchable, each one
//! opens its conversation in the Ask screen. Follows the "History" artboard.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use wm_i18n::Strings;
use wm_types::{Collection, ThreadSummary};

use crate::core;
use crate::icons::{icon_svg, Icon};

const DAY_MS: f64 = 86_400_000.0;

/// A history group: its heading key and which "days ago" values belong to it.
type Group = (&'static str, fn(u32) -> bool);

/// Local midnight (ms since the epoch) of the day containing `ms`.
fn day_start(ms: f64) -> f64 {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms));
    d.set_hours(0);
    d.set_minutes(0);
    d.set_seconds(0);
    d.set_milliseconds(0);
    d.get_time()
}

/// 0 today, 1 yesterday, up to 6 this week, 7+ earlier.
pub(crate) fn days_ago(created_at: i64) -> u32 {
    let today = day_start(js_sys::Date::now());
    let item = day_start(created_at as f64 * 1000.0);
    ((today - item) / DAY_MS).round().max(0.0) as u32
}

pub(crate) fn clock(created_at: i64, with_weekday: bool, locale: &str) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(created_at as f64 * 1000.0));
    let hm = format!("{:02}:{:02}", d.get_hours(), d.get_minutes());
    if !with_weekday {
        return hm;
    }
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&opts, &"weekday".into(), &"short".into());
    let day = d
        .to_locale_date_string(locale, &opts)
        .as_string()
        .unwrap_or_default();
    format!("{day} {hm}")
}

pub(crate) fn demo(now_s: i64) -> Vec<ThreadSummary> {
    let t = |i: u32, title: &str, ago_h: i64, cites: u32, nf: bool| ThreadSummary {
        id: format!("t{i}"),
        collection_id: "demo0".into(),
        title: title.into(),
        created_at: now_s - ago_h * 3600,
        messages: 2,
        citations: cites,
        not_found: nf,
    };
    vec![
        t(
            1,
            "Which contracts have an uncapped liability clause?",
            1,
            3,
            false,
        ),
        t(
            2,
            "What is our notice period for terminating the Globex NDA?",
            2,
            0,
            true,
        ),
        t(
            3,
            "How many days of parental leave do employees get?",
            30,
            2,
            false,
        ),
        t(
            4,
            "Summarize the board's decisions on the 2027 budget",
            36,
            5,
            false,
        ),
        t(
            5,
            "Which clients asked for data deletion in 2026?",
            24 * 5,
            7,
            false,
        ),
    ]
}

#[component]
pub fn HistoryScreen(
    collections: RwSignal<Vec<Collection>>,
    t: Memo<Strings>,
    on_open: Callback<(String, String)>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let threads = RwSignal::new(Vec::<ThreadSummary>::new());
    // Typing searches again at every key: only the newest answer may be shown, and none once the screen is gone.
    let latest = core::Latest::new();
    let load = move |q: String| {
        if !core::available() {
            if crate::query("demo").is_some() {
                threads.set(demo((js_sys::Date::now() / 1000.0) as i64));
            }
            return;
        }
        let (latest, mine) = (latest.clone(), latest.start());
        spawn_local(async move {
            let params = if q.trim().is_empty() {
                json!({ "limit": 200 })
            } else {
                json!({ "query": q, "limit": 200 })
            };
            if let Ok(v) = core::action("thread_list", params).await {
                if let (true, Ok(l)) = (latest.current(mine), serde_json::from_value(v)) {
                    threads.set(l);
                }
            }
        });
    };
    load(String::new());

    let locale = move || t.with(|t| t.locale().html_lang().to_owned());
    let group = move |keys: Group| {
        let items: Vec<ThreadSummary> = threads
            .get()
            .into_iter()
            .filter(|th| (keys.1)(days_ago(th.created_at)))
            .collect();
        (!items.is_empty()).then(|| {
            view! {
                <section>
                    <h2 class="wm-sidebar__label" style="color: var(--wm-text-muted); padding-left: 0">{t.with(|t| t.get(keys.0))}</h2>
                    <div class="wm-card" style="padding: 0; overflow: hidden">
                        {items.into_iter().map(|th| {
                            let coll_name = collections.with(|c| c.iter().find(|c| c.id == th.collection_id).map(|c| c.name.clone())).unwrap_or_default();
                            let when = clock(th.created_at, days_ago(th.created_at) >= 2, &locale());
                            let (cid, tid) = (th.collection_id.clone(), th.id.clone());
                            view! {
                                <a href="#" style="display: flex; gap: var(--wm-space-4); align-items: center; padding: var(--wm-space-3) var(--wm-space-4); border-bottom: 1px solid var(--wm-border-default); color: var(--wm-text-primary); text-decoration: none"
                                    on:click=move |ev| { ev.prevent_default(); on_open.run((cid.clone(), tid.clone())); }>
                                    <span class="wm-icon" aria-hidden="true" style="color: var(--wm-text-muted)" inner_html=icon_svg(Icon::Message, 18)></span>
                                    <span style="flex: 1; min-width: 0">
                                        <span style="display: block; font-weight: 500">{th.title.clone()}</span>
                                        <span class="wm-text-small" style="color: var(--wm-text-muted)">{format!("{coll_name} · {when}")}</span>
                                    </span>
                                    {if th.not_found {
                                        view! { <span class="wm-badge">{t.with(|t| t.get("hist-not-found"))}</span> }.into_any()
                                    } else {
                                        view! { <span class="wm-badge wm-badge--accent"><span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Quote, 12)></span>{th.citations}</span> }.into_any()
                                    }}
                                </a>
                            }
                        }).collect_view()}
                    </div>
                </section>
            }
        })
    };
    let groups: [Group; 4] = [
        ("hist-today", |d| d == 0),
        ("hist-yesterday", |d| d == 1),
        ("hist-lastweek", |d| (2..7).contains(&d)),
        ("hist-earlier", |d| d >= 7),
    ];

    view! {
        <header class="wm-main__header">
            <h1 class="wm-text-title" style="margin: 0">{move || t.with(|t| t.get("nav-history"))}</h1>
            <div class="wm-search" style="width: 20rem; max-width: 100%">
                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Search, 16)></span>
                <label for="hs" class="wm-sr-only">{move || t.with(|t| t.get("hist-search"))}</label>
                <input id="hs" class="wm-input" placeholder=move || t.with(|t| t.get("hist-search"))
                    prop:value=move || query.get()
                    on:input=move |ev| { let q = event_target_value(&ev); query.set(q.clone()); load(q); } />
            </div>
        </header>
        <div class="wm-main__body" style="display: flex; flex-direction: column; gap: var(--wm-space-5); max-width: 55rem">
            {move || groups.iter().map(|g| group(*g)).collect_view()}
            {move || threads.with(|l| l.is_empty()).then(|| {
                let searching = !query.with(|q| q.trim().is_empty());
                view! {
                    <div class="wm-empty">
                        <span class="wm-empty__icon" aria-hidden="true" inner_html=icon_svg(Icon::History, 32)></span>
                        <h2 class="wm-empty__title">{t.with(|t| t.get("hist-empty-title"))}</h2>
                        <p class="wm-empty__text">{t.with(|t| t.get(if searching { "hist-no-match" } else { "hist-empty-body" }))}</p>
                    </div>
                }
            })}
        </div>
    }
}

/// "27 Nov" (English) or "27/11" (Vietnamese), local time.
pub(crate) fn short_date(created_at: i64, locale: &str) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(created_at as f64 * 1000.0));
    if locale.starts_with("vi") {
        return format!("{}/{}", d.get_date(), d.get_month() + 1);
    }
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&opts, &"day".into(), &"numeric".into());
    let _ = js_sys::Reflect::set(&opts, &"month".into(), &"short".into());
    d.to_locale_date_string(locale, &opts)
        .as_string()
        .unwrap_or_default()
}
