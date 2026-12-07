//! The CraftMann endorsement ("by CraftMann"): the mark and wordmark from the Welcome artboard, used on the
//! Welcome screen and in About. Plain text for the address: WiseMann never navigates its window away. (About's
//! "Send feedback" opens one fixed page through the desktop shell, in the user's browser.)

use leptos::prelude::*;
use wm_i18n::Strings;

const MARK: &str = r#"<svg width="18" height="18" viewBox="0 0 64 64" fill="none" aria-hidden="true"><rect x="6" y="8" width="13" height="48" rx="4" fill="currentColor"/><rect x="25.5" y="8" width="13" height="27" rx="4" class="cm-brass"/><rect x="45" y="8" width="13" height="48" rx="4" fill="currentColor"/></svg>"#;

#[component]
pub fn CraftMannBadge(
    t: Memo<Strings>,
    /// Also show the tagline and the address below.
    #[prop(optional)]
    full: bool,
    #[prop(optional)] centered: bool,
) -> impl IntoView {
    let align = if centered {
        "align-items: center; text-align: center"
    } else {
        "align-items: flex-start"
    };
    view! {
        <div style=format!("display: inline-flex; flex-direction: column; gap: 2px; {align}")>
            <span style="display: inline-flex; align-items: center; gap: var(--wm-space-2); color: var(--wm-text-primary)">
                <span class="wm-text-small" style="color: var(--wm-text-secondary)">{move || t.with(|t| t.get("wel-by"))}</span>
                <span style="display: inline-flex" inner_html=MARK></span>
                <span style="font-family: var(--wm-font-display); font-size: 15px; font-weight: 700; letter-spacing: -0.045em">"CraftMann"</span>
            </span>
            {full.then(|| view! {
                <span class="wm-text-caption" style="color: var(--wm-text-muted)">{move || t.with(|t| t.get("wel-by-tag"))}</span>
                <span class="wm-text-caption wm-mono" style="color: var(--wm-text-muted)">"craftmann.app"</span>
            })}
        </div>
    }
}
