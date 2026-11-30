//! WiseMann UI. M1: the app shell with theme and language switching (FR-SET-01, FR-SET-02).
//! Colours, type and spacing come only from `design/` classes and tokens; strings only from Fluent.

mod core;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::{locale_from_env, Strings};
use wm_types::{Locale, Settings, Theme};

#[allow(dead_code)]
#[path = "../../../design/rust/icons.rs"]
mod icons;
use icons::{icon_svg, Icon};

const OWL: &str = include_str!("../../../design/logo/wisemann-mark.svg");

/// Development outside the app: `?theme=dark&lang=vi`.
fn query(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    search.trim_start_matches('?').split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| v.to_owned())
    })
}

/// Theme and language go on `<html>`: `data-theme` (removed for System, so macOS decides and a live
/// appearance change follows with no code) and `lang` (Vietnamese gets its taller line height).
fn apply_to_page(s: &Settings) {
    let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    else {
        return;
    };
    match s.theme.html_attr() {
        Some(v) => {
            let _ = root.set_attribute("data-theme", v);
        }
        None => {
            let _ = root.remove_attribute("data-theme");
        }
    }
    let _ = root.set_attribute("lang", s.locale.html_lang());
}

/// Global state (spec 02, "UI routes and state"): settings live here; screen state stays local.
#[derive(Clone, Copy)]
struct Store {
    settings: RwSignal<Settings>,
}

impl Store {
    fn change(self, patch: Value) {
        // Optimistic: apply now, then let the core's answer (the saved truth) replace it.
        let mut next = serde_json::to_value(self.settings.get_untracked()).unwrap_or_default();
        if let (Some(n), Some(p)) = (next.as_object_mut(), patch.as_object()) {
            n.extend(p.clone());
        }
        if let Ok(s) = serde_json::from_value::<Settings>(next) {
            self.settings.set(s);
        }
        if core::available() {
            spawn_local(async move {
                if let Ok(saved) = core::action("settings_set", patch).await {
                    if let Ok(s) = serde_json::from_value::<Settings>(saved) {
                        self.settings.set(s);
                    }
                }
            });
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Home,
    Settings,
}

#[component]
fn NavItem(
    icon: Icon,
    label: Signal<String>,
    current: Signal<bool>,
    on_click: Callback<()>,
) -> impl IntoView {
    view! {
        <a class="wm-nav-item" href="#" aria-current=move || current.get().then_some("page")
            on:click=move |ev| { ev.prevent_default(); on_click.run(()); }>
            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(icon, 20)></span>
            <span>{move || label.get()}</span>
        </a>
    }
}

#[component]
fn Segmented<T: Copy + PartialEq + Send + Sync + 'static>(
    label: Signal<String>,
    options: Vec<(T, Signal<String>)>,
    value: Signal<T>,
    on_pick: Callback<T>,
) -> impl IntoView {
    view! {
        <div class="wm-segmented" role="group" aria-label=move || label.get()>
            {options.into_iter().map(|(v, text)| view! {
                <button type="button" aria-pressed=move || (value.get() == v).to_string()
                    on:click=move |_| on_pick.run(v)>{move || text.get()}</button>
            }).collect_view()}
        </div>
    }
}

#[component]
fn SettingsGeneral(store: Store, t: Memo<Strings>) -> impl IntoView {
    let s = move |k: &'static str| Signal::derive(move || t.with(|t| t.get(k)));
    let theme = Signal::derive(move || store.settings.get().theme);
    let locale = Signal::derive(move || store.settings.get().locale);
    view! {
        <section class="wm-main__body" style="display: flex; flex-direction: column; gap: var(--wm-space-6)">
            <h1 class="wm-text-title">{move || t.with(|t| t.get("settings-general"))}</h1>
            <div class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-4)">
                <h2 class="wm-text-heading">{move || t.with(|t| t.get("settings-appearance"))}</h2>
                <Segmented
                    label=s("settings-appearance")
                    options=vec![(Theme::Light, s("theme-light")), (Theme::Dark, s("theme-dark")), (Theme::System, s("theme-system"))]
                    value=theme
                    on_pick=Callback::new(move |v: Theme| store.change(json!({ "theme": v })))
                />
                <h2 class="wm-text-heading">{move || t.with(|t| t.get("language"))}</h2>
                <Segmented
                    label=s("language")
                    options=vec![(Locale::En, s("lang-name-en")), (Locale::Vi, s("lang-name-vi"))]
                    value=locale
                    on_pick=Callback::new(move |v: Locale| store.change(json!({ "locale": v })))
                />
            </div>
        </section>
    }
}

#[component]
fn App() -> impl IntoView {
    // Start from the URL (browser development) or the system language, then replace with the saved settings.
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
    let (view_, set_view) = signal(View::Home);
    let label = move |k: &'static str| t.with(|t| t.get(k));
    let sig = move |k: &'static str| Signal::derive(move || t.with(|t| t.get(k)));

    view! {
        <div class="wm-app">
            <nav class="wm-sidebar" aria-label=move || label("app-name")>
                <div class="wm-sidebar__brand">
                    <span class="wm-sidebar__mark" aria-hidden="true" inner_html=OWL></span>
                    <span class="wm-sidebar__brand-name">"Wise"<b>"Mann"</b></span>
                </div>
                <NavItem icon=Icon::Collection label=sig("nav-collections") current=Signal::derive(move || view_.get() == View::Home)
                    on_click=Callback::new(move |_| set_view.set(View::Home)) />
                <NavItem icon=Icon::History label=sig("nav-history") current=Signal::derive(|| false) on_click=Callback::new(|_| ()) />
                <NavItem icon=Icon::Settings label=sig("nav-settings") current=Signal::derive(move || view_.get() == View::Settings)
                    on_click=Callback::new(move |_| set_view.set(View::Settings)) />
                <div class="wm-sidebar__footer">
                    <div class="wm-sidebar__status">
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Offline, 16)></span>
                        <span>{move || label("status-offline")}</span>
                    </div>
                </div>
            </nav>
            <main class="wm-main">
                {move || match view_.get() {
                    View::Settings => view! { <SettingsGeneral store=store t=t /> }.into_any(),
                    View::Home => view! {
                        <div class="wm-main__body">
                            <div class="wm-empty">
                                <h1 class="wm-text-title">{move || label("app-name")}</h1>
                                <p class="wm-text-body">{move || label("app-tagline")}</p>
                            </div>
                        </div>
                    }.into_any(),
                }}
            </main>
        </div>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}
