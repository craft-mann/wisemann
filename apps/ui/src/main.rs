//! WiseMann UI. M0: the app shell with the sidebar from the canvas, in light and dark, en and vi.
//! Colours, type and spacing come only from `design/` classes and tokens; strings only from Fluent.

use leptos::prelude::*;
use wm_i18n::{Locale, Strings};

#[allow(dead_code)]
#[path = "../../../design/rust/icons.rs"]
mod icons;
use icons::{icon_svg, Icon};

const OWL: &str = include_str!("../../../design/logo/wisemann-mark.svg");

/// Theme and language come from the URL during development (`?theme=dark&lang=vi`); the settings
/// store replaces this in M1.
fn query(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    search.trim_start_matches('?').split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| v.to_owned())
    })
}

fn apply_root_attrs(theme: Option<&str>, locale: Locale) {
    let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    else {
        return;
    };
    match theme {
        Some("light") | Some("dark") => {
            let _ = root.set_attribute("data-theme", theme.unwrap_or_default());
        }
        _ => {
            let _ = root.remove_attribute("data-theme"); // System
        }
    }
    let _ = root.set_attribute("lang", if locale == Locale::Vi { "vi" } else { "en" });
}

#[component]
fn NavItem(icon: Icon, label: String, current: bool) -> impl IntoView {
    view! {
        <a class="wm-nav-item" href="#" aria-current=current.then_some("page")>
            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(icon, 20)></span>
            <span>{label}</span>
        </a>
    }
}

#[component]
fn App(strings: StoredValue<Strings>) -> impl IntoView {
    let t = move |k: &str| strings.with_value(|s| s.get(k));
    view! {
        <div class="wm-app">
            <nav class="wm-sidebar" aria-label=t("app-name")>
                <div class="wm-sidebar__brand">
                    <span class="wm-sidebar__mark" aria-hidden="true" inner_html=OWL></span>
                    <span class="wm-sidebar__brand-name">"Wise"<b>"Mann"</b></span>
                </div>
                <NavItem icon=Icon::Collection label=t("nav-collections") current=true />
                <NavItem icon=Icon::History label=t("nav-history") current=false />
                <NavItem icon=Icon::Settings label=t("nav-settings") current=false />
                <div class="wm-sidebar__footer">
                    <div class="wm-sidebar__status">
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Offline, 16)></span>
                        <span>{t("status-offline")}</span>
                    </div>
                </div>
            </nav>
            <main class="wm-main">
                <div class="wm-main__body">
                    <div class="wm-empty">
                        <h1 class="wm-text-title">{t("app-name")}</h1>
                        <p class="wm-text-body">{t("app-tagline")}</p>
                    </div>
                </div>
            </main>
        </div>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    let locale = query("lang")
        .map(|l| Locale::from_tag(&l))
        .unwrap_or(Locale::En);
    apply_root_attrs(query("theme").as_deref(), locale);
    let strings = StoredValue::new(Strings::new(locale));
    leptos::mount::mount_to_body(move || view! { <App strings=strings /> });
}
