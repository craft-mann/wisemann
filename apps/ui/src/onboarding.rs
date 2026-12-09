//! First run (spec 03, FR-ONB-01..07): Welcome, then Models (hardware-aware choice and download), then
//! the first collection. Shown while there is no collection and no answer model, so a fresh install lands
//! here and an existing one never does.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::Strings;
use wm_types::{CatalogModel, Collection, Fit, InstalledModel, Locale, ModelRole, SystemInfo};

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};
use crate::{Segmented, Store};

const GB: f64 = 1_073_741_824.0;
const EMBED: &str = "bge-m3-q8_0";
const RERANK: &str = "bge-reranker-v2-m3-q8_0";

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Welcome,
    Models,
    Collection,
}

fn gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / GB)
}

#[component]
fn Steps(step: Step, t: Memo<Strings>) -> impl IntoView {
    let item = move |me: Step, n: &'static str, key: &'static str| {
        let (idx, cur) = (me as u8, step as u8);
        let style = if idx < cur {
            "background: var(--wm-accent-soft); color: var(--wm-accent-text)"
        } else if idx == cur {
            "background: var(--wm-text-primary); color: var(--wm-bg-surface)"
        } else {
            "background: var(--wm-bg-subtle); color: var(--wm-text-secondary)"
        };
        view! {
            <li aria-current=(idx == cur).then_some("step")
                style=format!("display: flex; align-items: center; gap: var(--wm-space-2); padding: 4px var(--wm-space-3); border-radius: var(--wm-radius-full); font-size: 13px; {style}")>
                {if idx < cur { view! { <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Check, 14)></span> }.into_any() } else { n.into_any() }}
                " "{move || t.with(|t| t.get(key))}
            </li>
        }
    };
    view! {
        <ol aria-label=move || t.with(|t| t.get("onb-steps")) style="list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: var(--wm-space-2)">
            {item(Step::Welcome, "1", "onb-st1")}
            {item(Step::Models, "2", "onb-st2")}
            {item(Step::Collection, "3", "onb-st3")}
        </ol>
    }
}

#[component]
fn Brand() -> impl IntoView {
    view! {
        <div style="display: flex; align-items: center; gap: var(--wm-space-3)">
            <span class="wm-sidebar__mark" aria-hidden="true" inner_html=crate::OWL></span>
            <span class="wm-sidebar__brand-name">"Wise"<b>"Mann"</b></span>
        </div>
    }
}

#[component]
pub fn Onboarding(
    store: Store,
    t: Memo<Strings>,
    collections: RwSignal<Vec<Collection>>,
    on_done: Callback<Option<String>>,
) -> impl IntoView {
    let step = RwSignal::new(Step::Welcome);
    let catalog = RwSignal::new(Vec::<CatalogModel>::new());
    let installed = RwSignal::new(Vec::<InstalledModel>::new());
    let system = RwSignal::new(None::<SystemInfo>);
    let chosen = RwSignal::new(None::<String>);
    let name = RwSignal::new(String::new());
    let folder = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    // Every task below can end after this screen is gone (it is removed as soon as the first collection exists).
    let alive = core::Alive::new();
    let alive_sv = StoredValue::new(alive.clone());

    let refresh = move || {
        if !core::available() {
            return;
        }
        let Some(alive) = alive_sv.try_get_value() else {
            return;
        };
        spawn_local(async move {
            if let Ok(v) = core::action("catalog_list", Value::Null).await {
                if let (true, Ok(c)) = (alive.ok(), serde_json::from_value::<Vec<CatalogModel>>(v))
                {
                    if chosen.get_untracked().is_none() {
                        chosen.set(
                            c.iter()
                                .find(|m| m.recommended && m.role == ModelRole::Answer)
                                .map(|m| m.id.clone()),
                        );
                    }
                    catalog.set(c);
                }
            }
            if let Ok(v) = core::action("model_list", Value::Null).await {
                if let (true, Ok(i)) = (alive.ok(), serde_json::from_value(v)) {
                    installed.set(i);
                }
            }
        });
    };
    if core::available() {
        refresh();
        let handle = set_interval_with_handle(refresh, std::time::Duration::from_millis(1500)).ok();
        on_cleanup(move || {
            if let Some(h) = handle {
                h.clear();
            }
        });
        let screen = alive.clone();
        spawn_local(async move {
            if let Ok(v) = core::action("system_info", Value::Null).await {
                if screen.ok() {
                    system.set(serde_json::from_value(v).ok());
                }
            }
        });
    }
    if !core::available() && crate::query("demo").is_some() {
        let (c, _, sys) = crate::models::demo();
        chosen.set(
            c.iter()
                .find(|m| m.recommended && m.role == ModelRole::Answer)
                .map(|m| m.id.clone()),
        );
        // A fresh install has nothing downloaded yet.
        catalog.set(
            c.into_iter()
                .map(|m| CatalogModel {
                    installed: false,
                    ..m
                })
                .collect(),
        );
        system.set(Some(sys));
    }
    let s = move |k: &'static str| Signal::derive(move || t.with(|t| t.get(k)));

    // Models the user needs: the chosen answer model, the search helper and the reranker.
    let wanted = move || {
        let mut ids: Vec<String> = chosen.get_untracked().into_iter().collect();
        ids.push(EMBED.into());
        ids.push(RERANK.into());
        ids
    };
    let total_bytes = move || {
        let w = wanted();
        catalog.with(|c| {
            c.iter()
                .filter(|m| w.contains(&m.id) && !m.installed)
                .map(|m| m.size_bytes)
                .sum::<u64>()
        })
    };
    let download_and_continue = move |_| {
        let ids = wanted();
        step.set(Step::Collection);
        spawn_local(async move {
            for id in ids {
                let _ = core::action("model_download", json!({ "model": id })).await;
            }
        });
    };
    let progress = move || {
        let w = wanted();
        installed.with(|l| {
            let (mut done, mut total) = (0u64, 0u64);
            for m in l.iter().filter(|m| w.contains(&m.id)) {
                total += m.size_bytes;
                done += if m.status == "ready" {
                    m.size_bytes
                } else {
                    m.downloaded_bytes
                };
            }
            (done * 100).checked_div(total).unwrap_or(0)
        })
    };
    let finish = move |with_folder: bool| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let n = name.get_untracked().trim().to_owned();
        let n = if n.is_empty() {
            t.with_untracked(|t| t.get("onb-coll-default"))
        } else {
            n
        };
        let path = folder.get_untracked().filter(|_| with_folder);
        let alive = alive_sv.get_value();
        spawn_local(async move {
            let mut id = None;
            if with_folder
                && core::action("collection_create", json!({ "name": n }))
                    .await
                    .is_ok()
            {
                if let Some(p) = path {
                    let _ = core::action(
                        "source_add",
                        json!({ "collection": n, "path": p, "recursive": true }),
                    )
                    .await;
                }
                if let Ok(v) = core::action("collection_list", Value::Null).await {
                    if let Ok(l) = serde_json::from_value::<Vec<Collection>>(v) {
                        id = l.iter().find(|c| c.name == n).map(|c| c.id.clone());
                        collections.set(l);
                    }
                }
            }
            // `busy` is this screen's; `collections` and `on_done` belong to the app and stay valid.
            if alive.ok() {
                busy.set(false);
            }
            on_done.run(id);
        });
    };
    let locale = Signal::derive(move || store.settings.get().locale);

    view! {
        <div class="wm-app" style="flex: 1; min-width: 0; flex-direction: column">
            {move || match step.get() {
                Step::Welcome => view! {
                    <div style="flex: 1; display: flex; flex-direction: column; padding: var(--wm-space-6) var(--wm-space-8); min-height: 0; overflow: auto">
                        <div style="display: flex; justify-content: flex-end">
                            <Segmented label=s("language")
                                options=vec![(Locale::En, s("lang-name-en")), (Locale::Vi, s("lang-name-vi"))]
                                value=locale on_pick=Callback::new(move |v: Locale| store.change(json!({ "locale": v }))) />
                        </div>
                        <div style="margin: auto; max-width: 38rem; display: flex; flex-direction: column; align-items: center; text-align: center; gap: var(--wm-space-5); padding: var(--wm-space-6) 0">
                            <div style="width: 8rem; height: 8rem; border-radius: var(--wm-radius-full); background: var(--wm-sun-soft); display: grid; place-items: center">
                                <span class="wm-owl-fit" style="width: 5rem; height: 5rem; display: block" aria-hidden="true" inner_html=crate::OWL></span>
                            </div>
                            <div style="display: flex; flex-direction: column; align-items: center; gap: 2px">
                                <span class="wm-sidebar__brand-name" style="font-size: 26px; line-height: 34px">"Wise"<b>"Mann"</b></span>
                                <crate::brand::CraftMannBadge t=t full=true centered=true />
                            </div>
                            <h1 class="wm-text-display" style="margin: 0">{move || t.with(|t| t.get("wel-title"))}</h1>
                            <p class="wm-text-body-lg" style="margin: 0; color: var(--wm-text-secondary)">{move || t.with(|t| t.get("wel-body"))}</p>
                            <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); gap: var(--wm-space-3); width: 100%; text-align: left">
                                {[("wel-p1", "wel-p1d", "wm-tile", Icon::ShieldCheck), ("wel-p2", "wel-p2d", "wm-tile wm-tile--sun", Icon::Quote), ("wel-p3", "wel-p3d", "wm-tile wm-tile--coral", Icon::Offline)].into_iter().map(|(a, b, class, icon)| view! {
                                    <div class="wm-card wm-card--compact" style="display: flex; flex-direction: column; gap: var(--wm-space-2)">
                                        <span class=class aria-hidden="true" inner_html=icon_svg(icon, 20)></span>
                                        <div class="wm-text-subheading">{move || t.with(|t| t.get(a))}</div>
                                        <div class="wm-text-small" style="color: var(--wm-text-secondary)">{move || t.with(|t| t.get(b))}</div>
                                    </div>
                                }).collect_view()}
                            </div>
                            <button type="button" class="wm-btn wm-btn--primary wm-btn--lg" on:click=move |_| step.set(Step::Models)>{move || t.with(|t| t.get("wel-start"))}</button>
                            <p class="wm-text-caption" style="margin: 0; color: var(--wm-text-muted)">{move || t.with(|t| t.get("wel-foot"))}</p>
                        </div>
                    </div>
                }.into_any(),
                Step::Models => view! {
                    <div style="flex: 1; padding: var(--wm-space-6) var(--wm-space-8) var(--wm-space-8); min-height: 0; overflow: auto">
                        <div style="max-width: 57rem; margin: 0 auto; display: flex; flex-direction: column; gap: var(--wm-space-5)">
                            <header style="display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--wm-space-4)">
                                <Brand /><Steps step=Step::Models t=t />
                            </header>
                            <div>
                                <h1 class="wm-text-display" style="margin: 0">{move || t.with(|t| t.get("onb-title"))}</h1>
                                <p class="wm-text-body-lg" style="margin: var(--wm-space-2) 0 0; color: var(--wm-text-secondary); max-width: 41rem">{move || t.with(|t| t.get("onb-body"))}</p>
                            </div>
                            <section aria-label=move || t.with(|t| t.get("onb-hw")) style="display: grid; grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr)); gap: var(--wm-space-3)">
                                {move || system.get().map(|i| view! {
                                    <div class="wm-stat"><div class="wm-stat__label">{t.with(|t| t.get("onb-chip"))}</div><div class="wm-stat__value">{i.chip.clone()}</div></div>
                                    <div class="wm-stat"><div class="wm-stat__label">{t.with(|t| t.get("models-stat-memory"))}</div><div class="wm-stat__value">{t.with(|t| tr(t, "models-gb-total", &[("gb", &format!("{:.0}", i.memory_bytes as f64 / GB))]))}</div></div>
                                    <div class="wm-stat"><div class="wm-stat__label">{t.with(|t| t.get("models-stat-accel"))}</div><div class="wm-stat__value">"Metal"</div></div>
                                    {i.disk_free_bytes.map(|d| view! { <div class="wm-stat"><div class="wm-stat__label">{t.with(|t| t.get("models-stat-disk"))}</div><div class="wm-stat__value">{t.with(|t| tr(t, "models-gb-total", &[("gb", &format!("{:.0}", d as f64 / GB))]))}</div></div> })}
                                })}
                            </section>
                            <fieldset style="border: 0; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--wm-space-3)">
                                <legend class="wm-text-heading" style="margin-bottom: var(--wm-space-3); font-family: var(--wm-font-display)">{move || t.with(|t| t.get("onb-answer-model"))}</legend>
                                {move || catalog.get().into_iter().filter(|m| m.role == ModelRole::Answer).map(|m| {
                                    let id = m.id.clone();
                                    let id2 = m.id.clone();
                                    let blocked = m.fit == Fit::WontFit;
                                    let (est, size) = (m.estimate_bytes, m.size_bytes);
                                    view! {
                                        <label class="wm-radio-card">
                                            <input type="radio" name="model" disabled=blocked
                                                prop:checked=move || chosen.get().as_deref() == Some(id.as_str())
                                                on:change=move |_| chosen.set(Some(id2.clone())) />
                                            <span style="flex: 1; display: flex; flex-direction: column; gap: 2px">
                                                <span style="display: flex; flex-wrap: wrap; gap: var(--wm-space-2); align-items: center">
                                                    <span class="wm-text-subheading">{m.name.clone()}</span>
                                                    {m.recommended.then(|| view! { <span class="wm-badge wm-badge--accent">{t.with(|t| t.get("models-recommended"))}</span> })}
                                                    {(m.fit == Fit::Slow).then(|| view! { <span class="wm-badge wm-badge--warning">{t.with(|t| t.get("fit-slow"))}</span> })}
                                                    {blocked.then(|| view! { <span class="wm-badge wm-badge--danger">{t.with(|t| t.get("fit-wont"))}</span> })}
                                                </span>
                                                <span style="color: var(--wm-text-secondary)">{t.with(|t| tr(t, "models-memory", &[("gb", &gb(est))]))}</span>
                                            </span>
                                            <span class="wm-text-small" style="text-align: right; color: var(--wm-text-secondary); white-space: nowrap">{t.with(|t| tr(t, "model-size", &[("gb", &gb(size))]))}</span>
                                        </label>
                                    }
                                }).collect_view()}
                            </fieldset>
                            <div class="wm-card wm-card--compact" style="display: flex; flex-wrap: wrap; justify-content: space-between; gap: var(--wm-space-2)">
                                <div><div class="wm-text-subheading">{move || t.with(|t| t.get("models-search"))}</div>
                                <div class="wm-text-small" style="color: var(--wm-text-secondary)">{move || t.with(|t| t.get("onb-search-desc"))}</div></div>
                            </div>
                            <div style="display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--wm-space-3)">
                                <button type="button" class="wm-btn" on:click=move |_| step.set(Step::Welcome)>{move || t.with(|t| t.get("onb-back"))}</button>
                                <div style="display: flex; align-items: center; gap: var(--wm-space-4)">
                                    <span class="wm-text-small" style="color: var(--wm-text-secondary)">{move || t.with(|t| tr(t, "onb-total", &[("gb", &gb(total_bytes()))]))}</span>
                                    <button type="button" class="wm-btn wm-btn--primary wm-btn--lg" disabled=move || chosen.with(|c| c.is_none()) on:click=download_and_continue>
                                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Download, 18)></span>
                                        {move || t.with(|t| t.get("onb-dl"))}
                                    </button>
                                </div>
                            </div>
                        </div>
                    </div>
                }.into_any(),
                Step::Collection => view! {
                    <div style="flex: 1; padding: var(--wm-space-6) var(--wm-space-8) var(--wm-space-8); min-height: 0; overflow: auto">
                        <div style="max-width: 40rem; margin: 0 auto; display: flex; flex-direction: column; gap: var(--wm-space-5)">
                            <header style="display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--wm-space-4)">
                                <Brand /><Steps step=Step::Collection t=t />
                            </header>
                            <div>
                                <h1 class="wm-text-display" style="margin: 0">{move || t.with(|t| t.get("onb-coll-title"))}</h1>
                                <p class="wm-text-body-lg" style="margin: var(--wm-space-2) 0 0; color: var(--wm-text-secondary)">{move || t.with(|t| t.get("onb-coll-body"))}</p>
                            </div>
                            <div class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-4)">
                                <div class="wm-field">
                                    <label class="wm-field__label" for="onb-name">{move || t.with(|t| t.get("onb-coll-name"))}</label>
                                    <input id="onb-name" class="wm-input" placeholder=move || t.with(|t| t.get("onb-coll-default"))
                                        prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                                </div>
                                <div style="display: flex; flex-wrap: wrap; align-items: center; gap: var(--wm-space-3)">
                                    <button type="button" class="wm-btn" on:click=move |_| {
                                        let alive = alive_sv.get_value();
                                        spawn_local(async move {
                                            if let (true, Some(p)) = (alive.ok(), core::pick_paths(true).await.into_iter().next()) { folder.set(Some(p)); }
                                        })
                                    }>
                                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::FolderPlus, 18)></span>
                                        {move || t.with(|t| t.get("onb-coll-choose"))}
                                    </button>
                                    {move || folder.get().map(|p| view! { <span class="wm-mono wm-text-small" style="overflow-wrap: anywhere">{t.with(|t| tr(t, "onb-coll-chosen", &[("path", &p)]))}</span> })}
                                </div>
                            </div>
                            {move || {
                                let pct = progress();
                                view! {
                                    <div class="wm-card wm-card--compact" style="display: flex; flex-direction: column; gap: var(--wm-space-2)">
                                        <span class="wm-text-small" style="color: var(--wm-text-secondary)">
                                            {t.with(|t| if pct >= 100 { t.get("onb-dl-done") } else { tr(t, "onb-dl-progress", &[("percent", &pct.to_string())]) })}
                                        </span>
                                        <div class="wm-progress" role="progressbar" aria-valuenow=pct.to_string() aria-valuemin="0" aria-valuemax="100">
                                            <div class="wm-progress__bar" style=format!("width: {pct}%")></div>
                                        </div>
                                    </div>
                                }
                            }}
                            <div style="display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--wm-space-3)">
                                <button type="button" class="wm-btn wm-btn--ghost" on:click=move |_| finish(false)>{move || t.with(|t| t.get("onb-coll-skip"))}</button>
                                <button type="button" class="wm-btn wm-btn--primary wm-btn--lg" disabled=move || busy.get() on:click=move |_| finish(true)>
                                    {move || t.with(|t| t.get("onb-coll-finish"))}
                                </button>
                            </div>
                        </div>
                    </div>
                }.into_any(),
            }}
        </div>
    }
}
