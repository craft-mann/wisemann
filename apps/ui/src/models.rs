//! The Models screen, following the "Models" artboard (spec 03, FR-MOD-01..04): engine switch, hardware
//! stats, installed models in a table, available models as compact cards, download progress.
//! Progress comes from polling `model_list`; every button is a core action.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::Strings;
use wm_types::{CatalogModel, Fit, InstalledModel, ModelRole, SystemInfo};

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};

const GB: f64 = 1_073_741_824.0;

fn gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / GB)
}

pub(crate) fn demo() -> (Vec<CatalogModel>, Vec<InstalledModel>, SystemInfo) {
    let m = |id: &str, name: &str, role, size: f64, est: f64, fit, rec, installed| CatalogModel {
        id: id.into(),
        role,
        name: name.into(),
        size_bytes: (size * GB) as u64,
        estimate_bytes: (est * GB) as u64,
        fit,
        context_tokens: 8192,
        recommended: rec,
        installed,
    };
    let inst = |id: &str, role, size: f64, status: &str, done: f64| InstalledModel {
        id: id.into(),
        role,
        engine: "builtin".into(),
        status: status.into(),
        size_bytes: (size * GB) as u64,
        downloaded_bytes: (done * GB) as u64,
        error_code: None,
    };
    (
        vec![
            m(
                "qwen3-8b-q4_k_m",
                "Qwen3 8B",
                ModelRole::Answer,
                4.7,
                7.2,
                Fit::Fits,
                true,
                true,
            ),
            m(
                "qwen3-4b-q4_k_m",
                "Qwen3 4B",
                ModelRole::Answer,
                2.3,
                4.1,
                Fit::Fits,
                false,
                true,
            ),
            m(
                "qwen3-32b-q4_k_m",
                "Qwen3 32B",
                ModelRole::Answer,
                18.4,
                22.0,
                Fit::Slow,
                false,
                false,
            ),
            m(
                "bge-m3-q8_0",
                "bge-m3",
                ModelRole::Embed,
                0.6,
                1.0,
                Fit::Fits,
                false,
                true,
            ),
            m(
                "bge-reranker-v2-m3-q8_0",
                "bge-reranker v2 m3",
                ModelRole::Rerank,
                0.6,
                1.0,
                Fit::Fits,
                false,
                true,
            ),
        ],
        vec![
            inst("qwen3-8b-q4_k_m", ModelRole::Answer, 4.7, "ready", 4.7),
            inst("qwen3-4b-q4_k_m", ModelRole::Answer, 2.3, "ready", 2.3),
            inst("bge-m3-q8_0", ModelRole::Embed, 0.6, "ready", 0.6),
            inst(
                "bge-reranker-v2-m3-q8_0",
                ModelRole::Rerank,
                0.6,
                "downloading",
                0.4,
            ),
        ],
        SystemInfo {
            chip: "Apple M3 Pro".into(),
            memory_bytes: (18.0 * GB) as u64,
            metal_budget_bytes: None,
            disk_free_bytes: Some((412.0 * GB) as u64),
            macos_version: "14.5".into(),
        },
    )
}

fn role_key(r: ModelRole) -> &'static str {
    match r {
        ModelRole::Answer => "role-answer",
        ModelRole::Embed => "role-search",
        ModelRole::Rerank => "role-rerank",
    }
}

#[component]
fn Stat(label: Signal<String>, value: Signal<String>) -> impl IntoView {
    view! {
        <div class="wm-stat">
            <div class="wm-stat__label">{move || label.get()}</div>
            <div class="wm-stat__value">{move || value.get()}</div>
        </div>
    }
}

#[component]
pub fn ModelsScreen(t: Memo<Strings>) -> impl IntoView {
    let catalog = RwSignal::new(Vec::<CatalogModel>::new());
    let installed = RwSignal::new(Vec::<InstalledModel>::new());
    let system = RwSignal::new(None::<SystemInfo>);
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
        spawn_local(async move {
            if let Ok(v) = core::action("system_info", Value::Null).await {
                system.set(serde_json::from_value(v).ok());
            }
        });
        // Poll so download progress moves; cheap when nothing is downloading.
        set_interval(refresh, std::time::Duration::from_millis(1500));
    } else {
        let (c, i, s) = demo();
        catalog.set(c);
        installed.set(i);
        system.set(Some(s));
    }
    let act = move |name: &'static str, id: String| {
        spawn_local(async move {
            let _ = core::action(name, json!({ "model": id })).await;
            refresh();
        });
    };
    let s = move |k: &'static str| Signal::derive(move || t.with(|t| t.get(k)));
    let name_of = move |id: &str| {
        catalog
            .with(|c| c.iter().find(|m| m.id == id).map(|m| m.name.clone()))
            .unwrap_or_else(|| id.to_owned())
    };

    let installed_row = move |m: InstalledModel| {
        let (id_rm, id_pause, id_dl) = (m.id.clone(), m.id.clone(), m.id.clone());
        let status = m.status.clone();
        let badge = match status.as_str() {
            "ready" => ("wm-badge", "status-ready"),
            "loaded" => ("wm-badge wm-badge--success", "model-loaded"),
            "downloading" => ("wm-badge wm-badge--accent", "model-downloading"),
            "paused" => ("wm-badge wm-badge--warning", "model-paused"),
            _ => ("wm-badge wm-badge--danger", "model-failed"),
        };
        let pct = (m.downloaded_bytes * 100)
            .checked_div(m.size_bytes)
            .unwrap_or(0);
        let label = move || {
            t.with(|t| {
                if badge.1 == "model-downloading" {
                    tr(t, badge.1, &[("percent", &pct.to_string())])
                } else {
                    t.get(badge.1)
                }
            })
        };
        view! {
            <tr>
                <td>
                    <div style="font-weight: 600">{name_of(&m.id)}</div>
                    <div class="wm-mono" style="color: var(--wm-text-muted); font-size: 12px">{format!("{}.gguf", m.id)}</div>
                </td>
                <td>{move || t.with(|t| t.get(role_key(m.role)))}</td>
                <td>{move || t.with(|t| tr(t, "model-size", &[("gb", &gb(m.size_bytes))]))}</td>
                <td>"—"</td>
                <td><span class=badge.0>{label}</span></td>
                <td>{
                    let (is_dl, is_ok) = (status == "downloading", status == "ready" || status == "loaded");
                    if is_dl {
                        view! { <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| act("model_pause", id_pause.clone())>{move || t.with(|t| t.get("model-pause"))}</button> }.into_any()
                    } else if is_ok {
                        view! { <button type="button" class="wm-btn wm-btn--sm wm-btn--danger" on:click=move |_| act("model_remove", id_rm.clone())>{move || t.with(|t| t.get("model-remove"))}</button> }.into_any()
                    } else {
                        view! { <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| act("model_download", id_dl.clone())>{move || t.with(|t| t.get("model-download"))}</button> }.into_any()
                    }
                }</td>
            </tr>
        }
    };

    let available_card = move |m: CatalogModel| {
        let id = m.id.clone();
        let blocked = m.fit == Fit::WontFit;
        let (est, size) = (m.estimate_bytes, m.size_bytes);
        view! {
            <div class="wm-card wm-card--compact" style="display: flex; flex-wrap: wrap; gap: var(--wm-space-4); align-items: center">
                <div style="flex: 1; min-width: 240px">
                    <div style="display: flex; gap: var(--wm-space-2); align-items: center; flex-wrap: wrap">
                        <span class="wm-text-subheading">{m.name.clone()}</span>
                        {m.recommended.then(|| view! { <span class="wm-badge wm-badge--accent">{move || t.with(|t| t.get("models-recommended"))}</span> })}
                        {(m.fit == Fit::Slow).then(|| view! { <span class="wm-badge wm-badge--warning">{move || t.with(|t| t.get("fit-slow"))}</span> })}
                        {blocked.then(|| view! { <span class="wm-badge wm-badge--danger">{move || t.with(|t| t.get("fit-wont"))}</span> })}
                    </div>
                    <div class="wm-text-small" style="color: var(--wm-text-secondary)">
                        {move || t.with(|t| tr(t, "models-memory", &[("gb", &gb(est))]))}
                    </div>
                </div>
                <span class="wm-text-small" style="color: var(--wm-text-muted)">{move || t.with(|t| tr(t, "model-size", &[("gb", &gb(size))]))}</span>
                <button type="button" class="wm-btn wm-btn--sm" disabled=blocked on:click=move |_| act("model_download", id.clone())>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Download, 16)></span>
                    {move || t.with(|t| t.get("model-download"))}
                </button>
            </div>
        }
    };

    let progress_card = move |m: InstalledModel| {
        let pct = (m.downloaded_bytes * 100)
            .checked_div(m.size_bytes)
            .unwrap_or(0);
        view! {
            <div class="wm-card wm-card--compact" style="display: flex; flex-direction: column; gap: var(--wm-space-2)">
                <div style="display: flex; flex-wrap: wrap; justify-content: space-between; gap: var(--wm-space-2)">
                    <span class="wm-text-subheading">{name_of(&m.id)}</span>
                    <span class="wm-text-small" style="color: var(--wm-text-secondary)">
                        {move || t.with(|t| tr(t, "model-downloading", &[("percent", &pct.to_string())]))}
                    </span>
                </div>
                <div class="wm-progress" role="progressbar" aria-valuenow=pct.to_string() aria-valuemin="0" aria-valuemax="100" aria-label=name_of(&m.id)>
                    <div class="wm-progress__bar" style=format!("width: {pct}%")></div>
                </div>
            </div>
        }
    };

    view! {
        <header class="wm-main__header">
            <div>
                <h1 class="wm-text-title" style="margin: 0">{move || t.with(|t| t.get("models-title"))}</h1>
                <p style="margin: 2px 0 0; color: var(--wm-text-secondary)">{move || t.with(|t| t.get("models-subtitle"))}</p>
            </div>
            // Only the built-in engine exists so far; the others arrive with the LM Studio / Ollama adapters.
            <div class="wm-segmented" role="group" aria-label=move || t.with(|t| t.get("models-backend"))>
                <button type="button" aria-pressed="true">{move || t.with(|t| t.get("backend-builtin"))}</button>
                <button type="button" aria-pressed="false" disabled>{move || t.with(|t| t.get("backend-lmstudio"))}</button>
                <button type="button" aria-pressed="false" disabled>{move || t.with(|t| t.get("backend-ollama"))}</button>
                <button type="button" aria-pressed="false" disabled>{move || t.with(|t| t.get("backend-openai"))}</button>
            </div>
        </header>
        <div class="wm-main__body" style="display: flex; flex-direction: column; gap: var(--wm-space-5)">
            <section style="display: grid; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); gap: var(--wm-space-3)">
                <Stat label=s("models-stat-memory") value=Signal::derive(move || system.get().map(|i| t.with(|t| tr(t, "models-gb-total", &[("gb", &format!("{:.0}", i.memory_bytes as f64 / GB))]))).unwrap_or_default()) />
                <Stat label=s("models-stat-accel") value=Signal::derive(|| "Metal".to_owned()) />
                <Stat label=s("models-stat-context") value=Signal::derive(move || {
                    let k = catalog.with(|c| c.iter().find(|m| m.recommended).map(|m| m.context_tokens / 1024));
                    k.map(|k| t.with(|t| tr(t, "models-context-value", &[("k", &k.to_string())]))).unwrap_or_default()
                }) />
                <Stat label=s("models-stat-disk") value=Signal::derive(move || system.get().and_then(|i| i.disk_free_bytes).map(|b| t.with(|t| tr(t, "models-gb-total", &[("gb", &format!("{:.0}", b as f64 / GB))]))).unwrap_or_default()) />
            </section>
            <h2 class="wm-text-heading" style="margin: 0">{move || t.with(|t| t.get("models-installed"))}</h2>
            <div class="wm-table-wrap">
                <table class="wm-table">
                    <thead><tr>
                        <th>{move || t.with(|t| t.get("models-col-model"))}</th>
                        <th>{move || t.with(|t| t.get("models-col-role"))}</th>
                        <th>{move || t.with(|t| t.get("models-col-size"))}</th>
                        <th>{move || t.with(|t| t.get("models-col-speed"))}</th>
                        <th>{move || t.with(|t| t.get("models-col-status"))}</th>
                        <th><span class="wm-sr-only">{move || t.with(|t| t.get("models-col-actions"))}</span></th>
                    </tr></thead>
                    <tbody>{move || installed.get().into_iter().map(installed_row).collect_view()}</tbody>
                </table>
            </div>
            <h2 class="wm-text-heading" style="margin: 0">{move || t.with(|t| t.get("models-available"))}</h2>
            {move || {
                let have = installed.get();
                let (downloading, rest): (Vec<_>, Vec<_>) = (
                    have.iter().filter(|i| i.status == "downloading").cloned().collect(),
                    catalog.get().into_iter().filter(|m| !have.iter().any(|i| i.id == m.id)).collect(),
                );
                view! {
                    {rest.into_iter().map(available_card).collect_view()}
                    {downloading.into_iter().map(progress_card).collect_view()}
                }
            }}
        </div>
    }
}
