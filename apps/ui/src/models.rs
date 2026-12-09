//! The Models screen (spec 03, FR-MOD-01..04): engine switch, hardware stats, then ONE list of models. A model
//! that is not downloaded offers Download; one that is shows its state instead (In use, or Use this model).
//! Progress comes from polling `model_list`; every button is a core action.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::Strings;
use wm_types::{CatalogModel, Fit, InstalledModel, ModelRole, SystemInfo};

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};
use crate::Store;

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

/// The answer model that questions use now: the one chosen in Models if it is installed, else Qwen3 8B, then
/// 4B, then any installed answer model. Mirrors the daemon's rule.
pub(crate) fn effective_answer(
    chosen: Option<&str>,
    installed: &[InstalledModel],
    catalog: &[CatalogModel],
) -> Option<String> {
    let ready = |id: &str| {
        installed
            .iter()
            .any(|m| m.id == id && (m.status == "ready" || m.status == "loaded"))
    };
    chosen
        .filter(|id| ready(id))
        .map(str::to_owned)
        .or_else(|| {
            ["qwen3-8b-q4_k_m", "qwen3-4b-q4_k_m"]
                .iter()
                .find(|id| ready(id))
                .map(|id| (*id).to_owned())
        })
        .or_else(|| {
            catalog
                .iter()
                .find(|m| m.role == ModelRole::Answer && ready(&m.id))
                .map(|m| m.id.clone())
        })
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
pub fn ModelsScreen(store: Store, t: Memo<Strings>) -> impl IntoView {
    let catalog = RwSignal::new(Vec::<CatalogModel>::new());
    let installed = RwSignal::new(Vec::<InstalledModel>::new());
    let system = RwSignal::new(None::<SystemInfo>);
    // The poll's requests can end after the screen is gone: they check before writing.
    let alive = core::Alive::new();
    let alive_sv = StoredValue::new(alive.clone());
    let refresh = move || {
        if !core::available() {
            return;
        }
        // Called after an `await` too (`act`): the screen may be gone, and then so is the stored flag.
        let Some(alive) = alive_sv.try_get_value() else {
            return;
        };
        spawn_local(async move {
            if let Ok(v) = core::action("catalog_list", Value::Null).await {
                if let (true, Ok(c)) = (alive.ok(), serde_json::from_value(v)) {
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
        spawn_local(async move {
            if let Ok(v) = core::action("system_info", Value::Null).await {
                if alive.ok() {
                    system.set(serde_json::from_value(v).ok());
                }
            }
        });
        // Poll so download progress moves; cheap when nothing is downloading.
        // Stopped with the screen: a timer that outlives it writes to signals that are gone.
        let handle = set_interval_with_handle(refresh, std::time::Duration::from_millis(1500)).ok();
        on_cleanup(move || {
            if let Some(h) = handle {
                h.clear();
            }
        });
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
    let in_use = Memo::new(move |_| {
        let chosen = store.settings.with(|s| s.answer_model.clone());
        installed.with(|i| catalog.with(|c| effective_answer(chosen.as_deref(), i, c)))
    });

    let row = move |m: CatalogModel| {
        let id = m.id.clone();
        let state = {
            let id = id.clone();
            Memo::new(move |_| installed.with(|l| l.iter().find(|i| i.id == id).cloned()))
        };
        let blocked = m.fit == Fit::WontFit;
        let (est, size, role) = (m.estimate_bytes, m.size_bytes, m.role);
        let (id_dl, id_pause, id_rm, id_use, id_use_now) =
            (id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
        view! {
            <div class="wm-card wm-card--compact" style="display: flex; flex-direction: column; gap: var(--wm-space-3)">
                <div style="display: flex; flex-wrap: wrap; gap: var(--wm-space-4); align-items: center">
                    <div style="flex: 1; min-width: 15rem">
                        <div style="display: flex; gap: var(--wm-space-2); align-items: center; flex-wrap: wrap">
                            <span class="wm-text-subheading">{m.name.clone()}</span>
                            {m.recommended.then(|| view! { <span class="wm-badge wm-badge--accent">{move || t.with(|t| t.get("models-recommended"))}</span> })}
                            {(m.fit == Fit::Slow).then(|| view! { <span class="wm-badge wm-badge--warning">{move || t.with(|t| t.get("fit-slow"))}</span> })}
                            {blocked.then(|| view! { <span class="wm-badge wm-badge--danger">{move || t.with(|t| t.get("fit-wont"))}</span> })}
                        </div>
                        <div class="wm-text-small" style="color: var(--wm-text-secondary)">
                            {move || t.with(|t| format!("{} · {}", t.get(role_key(role)), tr(t, "models-memory", &[("gb", &gb(est))])))}
                        </div>
                    </div>
                    <span class="wm-text-small" style="color: var(--wm-text-muted)">{move || t.with(|t| tr(t, "model-size", &[("gb", &gb(size))]))}</span>
                    {move || match state.get() {
                        // Downloaded: a label or a switch instead of Download.
                        Some(i) if i.status == "ready" || i.status == "loaded" => {
                            let (idu, idr) = (id_use.clone(), id_rm.clone());
                            let current = in_use.get().as_deref() == Some(id_use_now.as_str());
                            view! {
                                <div style="display: flex; gap: var(--wm-space-2); align-items: center">
                                    {if role != ModelRole::Answer {
                                        view! { <span class="wm-badge wm-badge--success">{t.with(|t| t.get("models-installed"))}</span> }.into_any()
                                    } else if current {
                                        view! { <span class="wm-badge wm-badge--accent"><span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Check, 12)></span>{t.with(|t| t.get("model-in-use"))}</span> }.into_any()
                                    } else {
                                        view! { <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| store.change(json!({ "answer_model": idu.clone() }))>{t.with(|t| t.get("model-use"))}</button> }.into_any()
                                    }}
                                    <button type="button" class="wm-btn wm-btn--sm wm-btn--ghost wm-btn--danger" on:click=move |_| act("model_remove", idr.clone())>{t.with(|t| t.get("model-remove"))}</button>
                                </div>
                            }.into_any()
                        }
                        Some(i) if i.status == "downloading" => {
                            let idp = id_pause.clone();
                            view! { <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| act("model_pause", idp.clone())>{t.with(|t| t.get("model-pause"))}</button> }.into_any()
                        }
                        other => {
                            let idd = id_dl.clone();
                            let (label, note) = match other.as_ref().map(|i| i.status.as_str()) {
                                Some("paused") => ("model-resume", Some("model-paused")),
                                Some(_) => ("model-retry", Some("model-failed")),
                                None => ("model-download", None),
                            };
                            view! {
                                <div style="display: flex; gap: var(--wm-space-2); align-items: center">
                                    {note.map(|k| view! { <span class="wm-badge wm-badge--warning">{t.with(|t| t.get(k))}</span> })}
                                    <button type="button" class="wm-btn wm-btn--sm" disabled=blocked on:click=move |_| act("model_download", idd.clone())>
                                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Download, 16)></span>
                                        {t.with(|t| t.get(label))}
                                    </button>
                                </div>
                            }.into_any()
                        }
                    }}
                </div>
                {move || state.get().filter(|i| i.status == "downloading").map(|i| {
                    let pct = (i.downloaded_bytes * 100).checked_div(i.size_bytes).unwrap_or(0);
                    view! {
                        <div style="display: flex; flex-direction: column; gap: var(--wm-space-1)">
                            <div class="wm-progress" role="progressbar" aria-valuenow=pct.to_string() aria-valuemin="0" aria-valuemax="100">
                                <div class="wm-progress__bar" style=format!("width: {pct}%")></div>
                            </div>
                            <span class="wm-text-small" style="color: var(--wm-text-secondary)">{t.with(|t| tr(t, "model-downloading", &[("percent", &pct.to_string())]))}</span>
                        </div>
                    }
                })}
            </div>
        }
    };
    let s = move |k: &'static str| Signal::derive(move || t.with(|t| t.get(k)));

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
        <div class="wm-main__body" style="display: flex; flex-direction: column; gap: var(--wm-space-4)">
            <section style="display: grid; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); gap: var(--wm-space-3)">
                <Stat label=s("models-stat-memory") value=Signal::derive(move || system.get().map(|i| t.with(|t| tr(t, "models-gb-total", &[("gb", &format!("{:.0}", i.memory_bytes as f64 / GB))]))).unwrap_or_default()) />
                <Stat label=s("models-stat-accel") value=Signal::derive(|| "Metal".to_owned()) />
                <Stat label=s("models-stat-context") value=Signal::derive(move || {
                    let k = catalog.with(|c| c.iter().find(|m| m.recommended).map(|m| m.context_tokens / 1024));
                    k.map(|k| t.with(|t| tr(t, "models-context-value", &[("k", &k.to_string())]))).unwrap_or_default()
                }) />
                <Stat label=s("models-stat-disk") value=Signal::derive(move || system.get().and_then(|i| i.disk_free_bytes).map(|b| t.with(|t| tr(t, "models-gb-total", &[("gb", &format!("{:.0}", b as f64 / GB))]))).unwrap_or_default()) />
            </section>
            {move || catalog.get().into_iter().map(row).collect_view()}
        </div>
    }
}
