//! The on-screen confirmation for Confirm-tier actions that other apps ask for (spec 04, FR-AGT-07).
//! It is mounted once at the top of the app: whichever screen is open, a pending request appears over it,
//! shows exactly what would run, and nothing happens until the user answers.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::Strings;
use wm_types::{Confirmation, ToolPolicy};

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};
use crate::Store;

fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[component]
pub fn ConfirmHost(store: Store, t: Memo<Strings>) -> impl IntoView {
    let pending = RwSignal::new(Vec::<Confirmation>::new());
    if core::available() {
        let poll = move || {
            spawn_local(async move {
                if let Ok(v) = core::action("confirmation_list", Value::Null).await {
                    if let Ok(l) = serde_json::from_value::<Vec<Confirmation>>(v) {
                        // Only write when something changed, so an idle poll redraws nothing.
                        if pending.with_untracked(|p| *p != l) {
                            pending.set(l);
                        }
                    }
                }
            });
        };
        poll();
        set_interval(poll, std::time::Duration::from_millis(1000));
    } else if crate::query("confirm").is_some() {
        // `?demo=1&confirm=1` in a plain browser: a sample request, for design review.
        pending.set(vec![Confirmation {
            id: "demo".into(),
            client: "Terminal".into(),
            action: "source_add".into(),
            params: json!({ "collection": "Contracts 2026", "path": "~/Contracts" }),
            requested_at: 0,
            reads_content: crate::query("confirm").as_deref() == Some("read"),
        }]);
    }
    // The dialog follows the oldest request's id, not the list, so polling never rebuilds it.
    let first_id = Memo::new(move |_| pending.with(|p| p.first().map(|c| c.id.clone())));
    let answer = move |id: String, allow: bool| {
        spawn_local(async move {
            let _ = core::action("confirmation_answer", json!({ "id": id, "allow": allow })).await;
            pending.update(|p| p.retain(|c| c.id != id));
        });
    };
    move || {
        let id = first_id.get()?;
        let c = pending.with_untracked(|p| p.iter().find(|c| c.id == id).cloned())?;
        let (id1, id2, id3) = (id.clone(), id.clone(), id.clone());
        let action = c.action.clone();
        let always = {
            let action = action.clone();
            move |_| {
                let mut policy = store.settings.get_untracked().tool_policy;
                policy.insert(action.clone(), ToolPolicy::Allow);
                store.change(json!({ "tool_policy": policy }));
                answer(id2.clone(), true);
            }
        };
        let params: Vec<(String, String)> = c
            .params
            .as_object()
            .map(|o| o.iter().map(|(k, v)| (k.clone(), show(v))).collect())
            .unwrap_or_default();
        let key = format!("action-{}-desc", c.action);
        let client = c.client.clone();
        let client2 = c.client.clone();
        Some(view! {
            <div class="wm-scrim" style="z-index: 60; align-items: start; padding-top: 10rem">
                <div class="wm-dialog" role="dialog" aria-modal="true" aria-labelledby="confirm-title">
                    <div style="display: flex; align-items: center; gap: var(--wm-space-3)">
                        <span class="wm-tile wm-tile--sun" aria-hidden="true" inner_html=icon_svg(Icon::Terminal, 20)></span>
                        <span class="wm-text-small" style="color: var(--wm-text-secondary); font-weight: 600">{client.clone()}</span>
                    </div>
                    <h2 id="confirm-title" class="wm-dialog__title">{move || t.with(|t| tr(t, "confirm-title", &[("client", &client)]))}</h2>
                    <div>
                        <div class="wm-text-label" style="margin-bottom: var(--wm-space-2)">{move || t.with(|t| t.get("confirm-what"))}</div>
                        <ul style="margin: 0; padding: var(--wm-space-3) var(--wm-space-4); list-style: none; display: flex; flex-direction: column; gap: var(--wm-space-3); background: var(--wm-bg-subtle); border-radius: var(--wm-radius-md)">
                            <li style="display: flex; gap: var(--wm-space-3); align-items: flex-start">
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::CheckCircle, 18)></span>
                                <span>{move || t.with(|t| t.get(&key))}</span>
                            </li>
                            {params.into_iter().map(|(k, v)| view! {
                                <li style="display: flex; gap: var(--wm-space-3); align-items: flex-start">
                                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Info, 18)></span>
                                    <span><span class="wm-text-small" style="color: var(--wm-text-secondary)">{k}": "</span><span class="wm-mono" style="font-weight: 600; overflow-wrap: anywhere">{v}</span></span>
                                </li>
                            }).collect_view()}
                        </ul>
                    </div>
                    {c.reads_content.then(|| view! {
                        <div class="wm-banner wm-banner--warning">
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::AlertTriangle, 20)></span>
                            <div class="wm-banner__body">
                                <div class="wm-banner__title">{t.with(|t| t.get("confirm-privacy-title"))}</div>
                                {t.with(|t| tr(t, "confirm-privacy", &[("client", &client2)]))}
                            </div>
                        </div>
                    })}
                    <div class="wm-dialog__actions" style="flex-wrap: wrap">
                        <button type="button" class="wm-btn" on:click=move |_| answer(id1.clone(), false)>{move || t.with(|t| t.get("confirm-no"))}</button>
                        <button type="button" class="wm-btn" on:click=always>{move || t.with(|t| t.get("confirm-always"))}</button>
                        <button type="button" class="wm-btn wm-btn--primary" on:click=move |_| answer(id3.clone(), true)>{move || t.with(|t| t.get("confirm-once"))}</button>
                    </div>
                    <p class="wm-text-small" style="margin: 0; color: var(--wm-text-muted)">{move || t.with(|t| t.get("confirm-foot"))}</p>
                </div>
            </div>
        })
    }
}
