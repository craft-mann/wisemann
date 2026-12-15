//! The update notice (FR-SET-08): a banner when a newer WiseMann is out, only for people who turned "Check for
//! updates" on. It links to the release page and installs nothing.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;
use wm_i18n::Strings;
use wm_types::UpdateStatus;

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};
use crate::Store;

#[component]
pub fn UpdateBanner(store: Store, t: Memo<Strings>) -> impl IntoView {
    let status = RwSignal::new(None::<UpdateStatus>);
    let dismissed = RwSignal::new(false);
    // Asks again whenever the switch changes, so turning it on shows the result and turning it off clears it.
    let on = Memo::new(move |_| store.settings.get().update_check);
    Effect::new(move |_| {
        if !on.get() {
            status.set(None);
            return;
        }
        if core::available() {
            spawn_local(async move {
                if let Ok(v) = core::action("update_status", Value::Null).await {
                    if let Ok(s) = serde_json::from_value::<UpdateStatus>(v) {
                        // The screen may have gone, or the switch been turned off, while we waited.
                        if on.try_get_untracked().unwrap_or(false) {
                            let _ = status.try_set(Some(s));
                        }
                    }
                }
            });
        }
    });
    view! {
        <Show when=move || !dismissed.get() && status.get().is_some_and(|s| s.available)>
            <div class="wm-banner" role="status" style="margin: var(--wm-space-3) var(--wm-space-4) 0">
                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Info, 18)></span>
                <div class="wm-banner__body">
                    <div class="wm-banner__title">
                        {move || {
                            let v = status.get().and_then(|s| s.latest).unwrap_or_default();
                            t.with(|t| tr(t, "update-available", &[("v", &v)]))
                        }}
                    </div>
                    <div class="wm-text-caption" style="color: var(--wm-text-secondary)">{move || t.with(|t| t.get("update-brew"))}</div>
                </div>
                <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| {
                    spawn_local(async move { let _ = core::command("open_release", Value::Null).await; });
                }>
                    {move || t.with(|t| t.get("update-open"))}
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ExternalLink, 14)></span>
                </button>
                <button type="button" class="wm-btn wm-btn--sm wm-btn--ghost" on:click=move |_| dismissed.set(true)>
                    {move || t.with(|t| t.get("action-close"))}
                </button>
            </div>
        </Show>
    }
}
