//! The Models screen (spec 03): the pinned catalog with fit on this Mac, download, pause, remove.
//! Progress comes from polling `model_list`; every button is a core action.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::Strings;
use wm_types::{CatalogModel, Fit, InstalledModel, ModelRole};

use crate::core;
use crate::icons::{icon_svg, Icon};

const GB: f64 = 1_073_741_824.0;

fn gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / GB)
}

fn demo() -> (Vec<CatalogModel>, Vec<InstalledModel>) {
    let m = |id: &str, name: &str, role, gb: f64, est: f64, fit, rec, installed| CatalogModel {
        id: id.into(),
        role,
        name: name.into(),
        size_bytes: (gb * GB) as u64,
        estimate_bytes: (est * GB) as u64,
        fit,
        context_tokens: 8192,
        recommended: rec,
        installed,
    };
    (
        vec![
            m("qwen3-4b-q4_k_m", "Qwen3 4B", ModelRole::Answer, 2.3, 4.1, Fit::Fits, false, true),
            m("qwen3-8b-q4_k_m", "Qwen3 8B", ModelRole::Answer, 4.7, 7.2, Fit::Fits, true, false),
            m("qwen3-32b-q4_k_m", "Qwen3 32B", ModelRole::Answer, 18.4, 22.0, Fit::WontFit, false, false),
            m("bge-m3-q8_0", "BGE-M3", ModelRole::Embed, 0.6, 1.0, Fit::Fits, false, true),
        ],
        vec![],
    )
}

#[component]
pub fn ModelsScreen(t: Memo<Strings>) -> impl IntoView {
    let catalog = RwSignal::new(Vec::<CatalogModel>::new());
    let installed = RwSignal::new(Vec::<InstalledModel>::new());
    let refresh = move || {
        if !core::available() {
            return;
        }
        spawn_local(async move {
            if let Ok(v) = core::action("catalog_list", Value::Null).await {
                if let Ok(c) = serde_json::from_value(v) {
                    catalog.set(c);
                }
            }
            if let Ok(v) = core::action("model_list", Value::Null).await {
                if let Ok(i) = serde_json::from_value(v) {
                    installed.set(i);
                }
            }
        });
    };
    if core::available() {
        refresh();
        // Poll while anything is downloading; cheap otherwise.
        set_interval(refresh, std::time::Duration::from_millis(1500));
    } else {
        let (c, i) = demo();
        catalog.set(c);
        installed.set(i);
    }
    let act = move |name: &'static str, id: String| {
        spawn_local(async move {
            let _ = core::action(name, json!({ "model": id })).await;
            refresh();
        });
    };
    let row = move |m: CatalogModel| {
        let id = m.id.clone();
        let st = move || {
            let id = id.clone();
            installed.with(|l| l.iter().find(|i| i.id == id).cloned())
        };
        let (id_dl, id_pause, id_rm) = (m.id.clone(), m.id.clone(), m.id.clone());
        let blocked = m.fit == Fit::WontFit;
        let (est, size) = (m.estimate_bytes, m.size_bytes);
        let fit = m.fit;
        view! {
            <div class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-3)">
                <div style="display: flex; align-items: center; gap: var(--wm-space-3); flex-wrap: wrap">
                    <h3 class="wm-text-heading" style="margin: 0">{m.name.clone()}</h3>
                    {m.recommended.then(|| view! { <span class="wm-badge wm-badge--accent">{move || t.with(|t| t.get("models-recommended"))}</span> })}
                    {(fit == Fit::Slow).then(|| view! { <span class="wm-badge wm-badge--warning">{move || t.with(|t| t.get("fit-slow"))}</span> })}
                    {blocked.then(|| view! { <span class="wm-badge wm-badge--danger">{move || t.with(|t| t.get("fit-wont"))}</span> })}
                    <span class="wm-text-small" style="margin-left: auto">
                        {move || t.with(|t| crate::ask::tr(t, "model-size", &[("gb", &gb(size))]))}
                    </span>
                </div>
                <div class="wm-text-small">{move || t.with(|t| crate::ask::tr(t, "models-memory", &[("gb", &gb(est))]))}</div>
                {move || match st() {
                    Some(i) if i.status == "downloading" => {
                        let pct = (i.downloaded_bytes * 100).checked_div(i.size_bytes).unwrap_or(0);
                        let id = id_pause.clone();
                        view! {
                            <div class="wm-progress" role="progressbar" aria-valuenow=pct.to_string()><div class="wm-progress__bar" style=format!("width: {pct}%")></div></div>
                            <div style="display: flex; gap: var(--wm-space-3); align-items: center">
                                <span class="wm-text-small">{move || t.with(|t| crate::ask::tr(t, "model-downloading", &[("percent", &pct.to_string())]))}</span>
                                <button class="wm-btn wm-btn--sm" on:click=move |_| act("model_pause", id.clone())>{move || t.with(|t| t.get("model-pause"))}</button>
                            </div>
                        }.into_any()
                    }
                    Some(i) if i.status == "ready" || i.status == "loaded" => {
                        let id = id_rm.clone();
                        view! {
                            <div style="display: flex; gap: var(--wm-space-3); align-items: center">
                                <span class="wm-badge wm-badge--success">{move || t.with(|t| t.get("models-installed"))}</span>
                                <button class="wm-btn wm-btn--sm wm-btn--danger" on:click=move |_| act("model_remove", id.clone())>{move || t.with(|t| t.get("model-remove"))}</button>
                            </div>
                        }.into_any()
                    }
                    other => {
                        let id = id_dl.clone();
                        let note = other.map(|i| if i.status == "paused" { "model-paused" } else { "model-failed" });
                        view! {
                            <div style="display: flex; gap: var(--wm-space-3); align-items: center">
                                <button class="wm-btn wm-btn--sm wm-btn--primary" disabled=blocked on:click=move |_| act("model_download", id.clone())>
                                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Download, 16)></span>
                                    <span>{move || t.with(|t| t.get("model-download"))}</span>
                                </button>
                                {note.map(|k| view! { <span class="wm-text-small">{move || t.with(|t| t.get(k))}</span> })}
                            </div>
                        }.into_any()
                    }
                }}
            </div>
        }
    };
    let section = move |role: ModelRole, title: &'static str| {
        view! {
            <h2 class="wm-text-heading">{move || t.with(|t| t.get(title))}</h2>
            {move || catalog.get().into_iter().filter(|m| m.role == role).map(row).collect_view()}
        }
    };
    view! {
        <section class="wm-main__body" style="display: flex; flex-direction: column; gap: var(--wm-space-4)">
            <h1 class="wm-text-title">{move || t.with(|t| t.get("models-title"))}</h1>
            <p class="wm-text-small">{move || t.with(|t| t.get("models-subtitle"))}</p>
            {section(ModelRole::Answer, "models-answer")}
            {section(ModelRole::Embed, "models-search")}
            {section(ModelRole::Rerank, "models-rerank")}
        </section>
    }
}
