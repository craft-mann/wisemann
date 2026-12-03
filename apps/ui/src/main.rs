//! WiseMann UI. M1: the app shell with theme and language switching (FR-SET-01, FR-SET-02).
//! Colours, type and spacing come only from `design/` classes and tokens; strings only from Fluent.

mod answer;
mod ask;
mod brand;
mod collection;
mod compare;
mod confirm;
mod core;
mod history;
mod md;
mod models;
mod onboarding;
mod quick;
mod settings;
mod thinking;
mod viewer;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;
use wm_i18n::{locale_from_env, Strings};
use wm_types::{Collection, Locale, Settings, Theme};

#[allow(dead_code)]
#[path = "../../../design/rust/icons.rs"]
mod icons;
use icons::{icon_svg, Icon};

pub(crate) const OWL: &str = include_str!("../../../design/logo/wisemann-mark.svg");

/// Development outside the app: `?theme=dark&lang=vi`.
pub(crate) fn query(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    search.trim_start_matches('?').split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| v.to_owned())
    })
}

/// Theme and language go on `<html>`: `data-theme` (removed for System, so macOS decides and a live
/// appearance change follows with no code) and `lang` (Vietnamese gets its taller line height).
pub(crate) fn apply_to_page(s: &Settings) {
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
pub(crate) struct Store {
    pub(crate) settings: RwSignal<Settings>,
}

impl Store {
    pub(crate) fn change(self, patch: Value) {
        // Optimistic: apply now, then let the core's answer (the saved truth) replace it.
        let mut next = serde_json::to_value(self.settings.get_untracked()).unwrap_or_default();
        if let (Some(n), Some(p)) = (next.as_object_mut(), patch.as_object()) {
            n.extend(p.clone());
        }
        if let Ok(s) = serde_json::from_value::<Settings>(next) {
            self.settings.set(s);
        }
        if core::available() {
            // Settings that live outside the window (shortcut, menu-bar icon, login item, the tray menu's
            // language) are re-applied once they are saved.
            let system = ["open_at_login", "menu_bar", "global_shortcut", "locale"]
                .iter()
                .any(|k| patch.get(k).is_some());
            spawn_local(async move {
                if let Ok(saved) = core::action("settings_set", patch).await {
                    if let Ok(s) = serde_json::from_value::<Settings>(saved) {
                        self.settings.set(s);
                    }
                    if system {
                        let _ = core::command("apply_system_settings", Value::Null).await;
                    }
                }
            });
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Home,
    Manage,
    Compare,
    History,
    Models,
    Settings,
}

/// Sample data for `?demo=1` in a plain browser (screenshots, design review): no core is needed.
fn demo_collections() -> Vec<Collection> {
    let stats = wm_types::CollectionStats {
        sources: 1,
        files: 12,
        passages: 340,
        types: [("pdf".to_owned(), 8), ("docx".to_owned(), 4)]
            .into_iter()
            .collect(),
        ..Default::default()
    };
    ["Company handbook", "Contracts"]
        .iter()
        .enumerate()
        .map(|(i, n)| Collection {
            id: format!("demo{i}"),
            name: (*n).into(),
            created_at: 0,
            updated_at: 0,
            strict_citations: true,
            stats: stats.clone(),
        })
        .collect()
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
pub(crate) fn Segmented<T: Copy + PartialEq + Send + Sync + 'static>(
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

    let collections = RwSignal::new(Vec::<Collection>::new());
    let current = RwSignal::new(None::<String>);
    if core::available() {
        spawn_local(async move {
            if let Ok(v) = core::action("collection_list", Value::Null).await {
                if let Ok(list) = serde_json::from_value::<Vec<Collection>>(v) {
                    current.set(list.first().map(|c| c.id.clone()));
                    collections.set(list);
                }
            }
        });
    } else if query("demo").is_some() {
        if query("tick").is_some() {
            // Dev aid: touch the collections list every second, like the real refresh poll does, to prove
            // that open menus and typed text survive it.
            set_interval(
                move || collections.update(|_| ()),
                std::time::Duration::from_secs(1),
            );
        }
        let list = demo_collections();
        current.set(list.first().map(|c| c.id.clone()));
        collections.set(list);
    }

    // First run: no collection and no answer model (not even a partial download) means a fresh install.
    // `?demo=1&onboarding=1` shows it in a plain browser for design review.
    let first_run = RwSignal::new(query("onboarding").is_some());
    if core::available() {
        spawn_local(async move {
            let (Ok(c), Ok(m)) = (
                core::action("collection_list", Value::Null).await,
                core::action("model_list", Value::Null).await,
            ) else {
                return;
            };
            let c: Vec<Collection> = serde_json::from_value(c).unwrap_or_default();
            let m: Vec<wm_types::InstalledModel> = serde_json::from_value(m).unwrap_or_default();
            first_run.set(c.is_empty() && !m.iter().any(|m| m.role == wm_types::ModelRole::Answer));
        });
    }

    // Footer facts: the answer model that would be used now (8B if installed, else 4B, else any) and the
    // number of indexed files across collections.
    let active_model = RwSignal::new(None::<String>);
    let indexed_files =
        Memo::new(move |_| collections.with(|c| c.iter().map(|c| c.stats.files).sum::<u32>()));
    let refresh_model = move || {
        spawn_local(async move {
            let (Ok(inst), Ok(cat)) = (
                core::action("model_list", Value::Null).await,
                core::action("catalog_list", Value::Null).await,
            ) else {
                return;
            };
            let inst: Vec<wm_types::InstalledModel> =
                serde_json::from_value(inst).unwrap_or_default();
            let cat: Vec<wm_types::CatalogModel> = serde_json::from_value(cat).unwrap_or_default();
            let chosen = store.settings.with_untracked(|s| s.answer_model.clone());
            let pick = models::effective_answer(chosen.as_deref(), &inst, &cat);
            active_model
                .set(pick.and_then(|id| cat.iter().find(|m| m.id == id).map(|m| m.name.clone())));
        });
    };
    if core::available() {
        refresh_model();
        set_interval(refresh_model, std::time::Duration::from_secs(3));
    } else if query("demo").is_some() {
        active_model.set(Some("Qwen3 8B".into()));
    }

    Effect::new(move |_| apply_to_page(&store.settings.get()));
    let t = Memo::new(move |_| Strings::new(store.settings.with(|s| s.locale)));
    let (view_, set_view) = signal(View::Home);
    // The selected collection's id only changes when the selection does. Screens are built from this,
    // not from the live list, so a background refresh (indexing progress) never rebuilds them: that
    // would close menus, drop typed text and lose the conversation.
    let selected = Memo::new(move |_| {
        let cur = current.get();
        collections.with(|l| {
            l.iter()
                .find(|c| Some(&c.id) == cur.as_ref())
                .map(|c| c.id.clone())
        })
    });
    let selected_collection = move || {
        selected
            .get()
            .and_then(|id| collections.with_untracked(|l| l.iter().find(|c| c.id == id).cloned()))
    };
    let creating = RwSignal::new(false);
    // Bumped by Cmd+N so the Ask screen starts fresh even when it is already showing.
    let ask_epoch = RwSignal::new(0u32);
    let sidebar_hidden = RwSignal::new(false);
    // Tracks Cmd+N too, so the Ask screen is rebuilt (cleared) even when it is already showing.
    let selected_collection_fresh = move || {
        ask_epoch.track();
        selected_collection()
    };
    // A conversation chosen in History, opened by the Ask screen when it is built.
    let open_thread = RwSignal::new(None::<String>);
    // Keyboard shortcuts (FR-SET-05). Cmd+] and Cmd+Return belong to the Ask screen; ⌥ Space is global.
    window_event_listener(leptos::ev::keydown, move |ev| {
        if !ev.meta_key() || ev.alt_key() || ev.ctrl_key() {
            return;
        }
        let key = ev.key();
        match key.as_str() {
            "n" => {
                ev.prevent_default();
                open_thread.set(None);
                ask_epoch.update(|e| *e += 1);
                set_view.set(View::Home);
            }
            "f" => {
                ev.prevent_default();
                set_view.set(View::History);
                spawn_local(async move {
                    core::sleep(60).await;
                    core::focus_element("hs");
                });
            }
            "," => {
                ev.prevent_default();
                set_view.set(View::Settings);
            }
            "\\" => {
                ev.prevent_default();
                sidebar_hidden.update(|h| *h = !*h);
            }
            k if k.len() == 1 && k.chars().all(|c| ('1'..='9').contains(&c)) => {
                let i = k.parse::<usize>().unwrap_or(1) - 1;
                if let Some(id) = collections.with_untracked(|l| l.get(i).map(|c| c.id.clone())) {
                    ev.prevent_default();
                    open_thread.set(None);
                    current.set(Some(id));
                    set_view.set(View::Home);
                }
            }
            _ => {}
        }
    });
    // The quick-ask window asks this one to open something: a conversation, or the models screen.
    core::listen_event("navigate", move |p| {
        if let Some(c) = p["collection"].as_str() {
            if collections.with_untracked(|l| l.iter().any(|x| x.id == c)) {
                current.set(Some(c.to_owned()));
            }
        }
        match (p["view"].as_str(), p["thread"].as_str()) {
            (Some("models"), _) => set_view.set(View::Models),
            (_, Some(thread)) => {
                open_thread.set(Some(thread.to_owned()));
                set_view.set(View::Home);
            }
            _ => {}
        }
    });
    // Dropping folders or files on the window adds them to the current collection (FR-COL-02).
    let dragging = RwSignal::new(false);
    core::listen_event("tauri://drag-enter", move |_| dragging.set(true));
    core::listen_event("tauri://drag-leave", move |_| dragging.set(false));
    core::listen_event("tauri://drag-drop", move |p| {
        dragging.set(false);
        let Some(collection) = current.get_untracked() else {
            return;
        };
        let paths: Vec<String> = p["paths"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        spawn_local(async move {
            for path in paths {
                let _ = core::action(
                    "source_add",
                    serde_json::json!({ "collection": collection, "path": path, "recursive": true }),
                )
                .await;
            }
            if let Ok(v) = core::action("collection_list", Value::Null).await {
                if let Ok(l) = serde_json::from_value::<Vec<Collection>>(v) {
                    collections.set(l);
                }
            }
        });
    });
    // The answer being compared: (thread id, message id). Back returns to that conversation.
    let comparing = RwSignal::new(None::<(String, String)>);
    // The Settings tab to show; the version text beside the logo opens it on About.
    let settings_tab = RwSignal::new(settings::Tab::General);
    let label = move |k: &'static str| t.with(|t| t.get(k));
    let sig = move |k: &'static str| Signal::derive(move || t.with(|t| t.get(k)));

    view! {
        <div class="wm-app">
            <nav class="wm-sidebar" aria-label=move || label("app-name") style=move || if sidebar_hidden.get() { "display: none" } else { "" }>
                <div class="wm-sidebar__brand">
                    <span class="wm-sidebar__mark" aria-hidden="true" inner_html=OWL></span>
                    <span class="wm-sidebar__brand-name">"Wise"<b>"Mann"</b></span>
                    // The version sits beside the wordmark, small and muted (design: sidebar brand).
                    // It opens Settings on the About tab.
                    <a href="#" class="wm-mono wm-text-caption" style="align-self: flex-end; margin-bottom: 3px; color: var(--wm-text-on-sidebar-muted); text-decoration: none"
                        aria-label=move || t.with(|t| ask::tr(t, "set-about-ver", &[("v", env!("CARGO_PKG_VERSION"))]))
                        on:click=move |ev| { ev.prevent_default(); settings_tab.set(settings::Tab::About); set_view.set(View::Settings); }>
                        {env!("CARGO_PKG_VERSION")}
                    </a>
                </div>
                <div class="wm-sidebar__label">{move || label("nav-collections")}</div>
                {move || collections.get().into_iter().map(|c| {
                    let id = c.id.clone();
                    let id2 = id.clone();
                    view! {
                        <a class="wm-nav-item" href="#"
                            aria-current=move || (view_.get() == View::Home && current.get().as_deref() == Some(id.as_str())).then_some("page")
                            on:click=move |ev| { ev.prevent_default(); open_thread.set(None); current.set(Some(id2.clone())); set_view.set(View::Home); }>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Folder, 20)></span>
                            <span>{c.name.clone()}</span>
                            <span class="wm-nav-item__count">{c.stats.files}</span>
                        </a>
                    }
                }).collect_view()}
                <button class="wm-nav-item" type="button" on:click=move |_| creating.set(true)>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Plus, 20)></span>
                    <span>{move || label("nav-new-collection")}</span>
                </button>
                <div class="wm-sidebar__label">{move || label("nav-app")}</div>
                <NavItem icon=Icon::History label=sig("nav-history") current=Signal::derive(move || view_.get() == View::History)
                    on_click=Callback::new(move |_| set_view.set(View::History)) />
                <NavItem icon=Icon::Chip label=sig("nav-models") current=Signal::derive(move || view_.get() == View::Models)
                    on_click=Callback::new(move |_| set_view.set(View::Models)) />
                <NavItem icon=Icon::Settings label=sig("nav-settings") current=Signal::derive(move || view_.get() == View::Settings)
                    on_click=Callback::new(move |_| { settings_tab.set(settings::Tab::General); set_view.set(View::Settings); }) />
                <div class="wm-sidebar__footer">
                    <div style="display: flex; justify-content: space-between; gap: var(--wm-space-2)">
                        <span>{move || label("sb-model")}</span>
                        {move || match active_model.get() {
                            Some(name) => view! { <span style="color: var(--wm-text-on-sidebar)">{name}</span> }.into_any(),
                            None => view! { <span style="color: var(--wm-sun)">{label("sb-none")}</span> }.into_any(),
                        }}
                    </div>
                    <div style="display: flex; justify-content: space-between; gap: var(--wm-space-2)">
                        <span>{move || label("sb-indexed")}</span>
                        <span style="color: var(--wm-text-on-sidebar)">
                            {move || t.with(|t| ask::tr(t, "sb-files", &[("n", &indexed_files.get().to_string())]))}
                        </span>
                    </div>
                </div>
            </nav>
            <main class="wm-main">
                {move || match view_.get() {
                    View::Compare => match comparing.get_untracked() {
                        Some((tid, mid)) => view! {
                            <compare::CompareScreen message=mid t=t on_back=Callback::new(move |_| {
                                open_thread.set(Some(tid.clone()));
                                set_view.set(View::Home);
                            }) />
                        }.into_any(),
                        None => ().into_any(),
                    },
                    View::History => view! {
                        <history::HistoryScreen collections=collections t=t
                            on_open=Callback::new(move |(cid, tid): (String, String)| {
                                current.set(Some(cid));
                                open_thread.set(Some(tid));
                                set_view.set(View::Home);
                            }) />
                    }.into_any(),
                    View::Models => view! { <models::ModelsScreen store=store t=t /> }.into_any(),
                    View::Manage => match selected_collection() {
                        Some(c) => view! {
                            <collection::CollectionScreen collection=c collections=collections t=t
                                on_back=Callback::new(move |_| set_view.set(View::Home))
                                on_deleted=Callback::new(move |_| {
                                    current.set(collections.with_untracked(|l| l.first().map(|c| c.id.clone())));
                                    set_view.set(View::Home);
                                }) />
                        }.into_any(),
                        None => ().into_any(),
                    },
                    View::Settings => view! { <settings::SettingsScreen store=store t=t tab=settings_tab on_wiped=Callback::new(move |_| { collections.set(vec![]); current.set(None); open_thread.set(None); set_view.set(View::Home); }) /> }.into_any(),
                    View::Home => match selected_collection_fresh() {
                        Some(c) => view! { <ask::AskScreen collection=c t=t open_thread=open_thread.get_untracked() on_manage=Callback::new(move |_| set_view.set(View::Manage)) on_history=Callback::new(move |_| set_view.set(View::History)) on_models=Callback::new(move |_| set_view.set(View::Models)) on_compare=Callback::new(move |ids: (String, String)| { comparing.set(Some(ids)); set_view.set(View::Compare); }) /> }.into_any(),
                        None => view! {
                            <div class="wm-main__body">
                                <div class="wm-empty">
                                    <span class="wm-empty__icon" aria-hidden="true" inner_html=icon_svg(Icon::FolderPlus, 32)></span>
                                    <h1 class="wm-empty__title">{move || label("empty-collections-title")}</h1>
                                    <p class="wm-empty__text">{move || label("empty-collections-body")}</p>
                                </div>
                            </div>
                        }.into_any(),
                    },
                }}
            </main>
            <Show when=move || dragging.get()>
                <div style="position: fixed; inset: 0; z-index: 70; display: grid; place-items: center; background: var(--wm-accent-soft); border: 3px dashed var(--wm-accent); pointer-events: none">
                    <div style="display: flex; flex-direction: column; align-items: center; gap: var(--wm-space-2); text-align: center; padding: var(--wm-space-6)">
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::FolderPlus, 40)></span>
                        <div class="wm-text-heading">
                            {move || match selected_collection() {
                                Some(c) => t.with(|t| ask::tr(t, "drop-hint", &[("collection", &c.name)])),
                                None => t.with(|t| t.get("drop-no-collection")),
                            }}
                        </div>
                        <div class="wm-text-small" style="color: var(--wm-text-secondary)">{move || t.with(|t| t.get("drop-hint-sub"))}</div>
                    </div>
                </div>
            </Show>
            <confirm::ConfirmHost store=store t=t />
            <Show when=move || first_run.get()>
                <div style="position: fixed; inset: 0; z-index: 40; background: var(--wm-bg-canvas); display: flex">
                    <onboarding::Onboarding store=store t=t collections=collections
                        on_done=Callback::new(move |id: Option<String>| {
                            first_run.set(false);
                            if let Some(id) = id {
                                current.set(Some(id));
                                set_view.set(View::Home);
                            }
                        }) />
                </div>
            </Show>
            <Show when=move || creating.get()>
                <collection::NewCollection t=t collections=collections
                    on_close=Callback::new(move |_| creating.set(false))
                    on_created=Callback::new(move |id: String| {
                        creating.set(false);
                        current.set(Some(id));
                        set_view.set(View::Manage);
                    }) />
            </Show>
        </div>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    // The quick-ask window is the same app opened with `?window=quick`.
    if query("window").as_deref() == Some("quick") {
        leptos::mount::mount_to_body(quick::QuickRoot);
    } else {
        leptos::mount::mount_to_body(App);
    }
}
