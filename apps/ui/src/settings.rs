//! The Settings screen (spec 03, FR-SET-01..06): General, Privacy, Agents & CLI, About, following the
//! "Settings" and "Settings-agents" artboards. Only controls the core really backs are shown: nothing
//! here is a switch that does nothing. Every control is a `settings_set` or agent action.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::Strings;
use wm_types::{ActivityEntry, AgentClient, AgentStatus, Locale, Theme, UpdateStatus};

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};
use crate::{Segmented, Store};

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    General,
    Privacy,
    Shortcuts,
    Agents,
    About,
}

const MCP_SNIPPET: &str = r#"{
  "mcpServers": {
    "wisemann": {
      "command": "/Applications/WiseMann.app/Contents/MacOS/wm-mcp"
    }
  }
}"#;
const CLI_SNIPPET: &str = r#"/Applications/WiseMann.app/Contents/MacOS/wisemann ask "Which contracts renew in 2027?" --collection "Contracts 2026""#;

#[component]
pub(crate) fn Switch(
    label: Signal<String>,
    on: Signal<bool>,
    on_toggle: Callback<bool>,
) -> impl IntoView {
    view! {
        <button type="button" class="wm-switch" role="switch" aria-checked=move || on.get().to_string()
            aria-label=move || label.get() on:click=move |_| on_toggle.run(!on.get_untracked())></button>
    }
}

#[component]
pub(crate) fn Setting(
    title: Signal<String>,
    desc: Signal<String>,
    #[prop(optional)] mono: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="wm-setting" style="flex-wrap: wrap">
            <div class="wm-setting__text" style="flex: 1 1 15rem">
                <span style="font-weight: 500">{move || title.get()}</span>
                <span class=if mono { "wm-setting__desc wm-mono" } else { "wm-setting__desc" }>{move || desc.get()}</span>
            </div>
            {children()}
        </div>
    }
}

fn when(ts: i64, locale: &str) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ts as f64 * 1000.0));
    d.to_locale_string(locale, &js_sys::Object::new())
        .as_string()
        .unwrap_or_default()
}

#[component]
fn CopyBlock(text: &'static str, t: Memo<Strings>) -> impl IntoView {
    let copied = RwSignal::new(false);
    let alive = core::Alive::new();
    let copy = move |_| {
        if let Some(w) = web_sys::window() {
            let promise = w.navigator().clipboard().write_text(text);
            let alive = alive.clone();
            spawn_local(async move {
                if wasm_bindgen_futures::JsFuture::from(promise).await.is_ok() && alive.ok() {
                    copied.set(true);
                }
            });
        }
    };
    view! {
        <pre style="margin: 0; padding: var(--wm-space-3) var(--wm-space-4); background: var(--wm-bg-subtle); border: 1px solid var(--wm-border-default); border-radius: var(--wm-radius-md); overflow-x: auto; font: 400 14px/22px var(--wm-font-mono); color: var(--wm-text-primary); white-space: pre"><code>{text}</code></pre>
        <div><button type="button" class="wm-btn wm-btn--sm" on:click=copy>
            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(if copied.get() { Icon::Check } else { Icon::Copy }, 16)></span>
            {move || t.with(|t| t.get(if copied.get() { "ag-copied" } else { "ag-copy" }))}
        </button></div>
    }
}

#[component]
fn Agents(store: Store, t: Memo<Strings>) -> impl IntoView {
    let clients = RwSignal::new(Vec::<AgentClient>::new());
    let activity = RwSignal::new(Vec::<ActivityEntry>::new());
    // The poll's requests can end after this tab is closed: they check before writing.
    let alive = StoredValue::new(core::Alive::new());
    let refresh = move || {
        if !core::available() {
            return;
        }
        // Called after an `await` too (`act`): the tab may be gone, and then so is the stored flag.
        let Some(alive) = alive.try_get_value() else {
            return;
        };
        spawn_local(async move {
            if let Ok(v) = core::action("agent_client_list", Value::Null).await {
                if let (true, Ok(l)) = (alive.ok(), serde_json::from_value(v)) {
                    clients.set(l);
                }
            }
            if let Ok(v) = core::action("agent_activity_list", json!({ "limit": 30 })).await {
                if let (true, Ok(l)) = (alive.ok(), serde_json::from_value(v)) {
                    activity.set(l);
                }
            }
        });
    };
    refresh();
    // New clients and activity arrive from other processes: poll while this tab is open.
    let handle = set_interval_with_handle(refresh, std::time::Duration::from_secs(2)).ok();
    on_cleanup(move || {
        if let Some(h) = handle {
            h.clear();
        }
    });
    let on = Signal::derive(move || store.settings.get().agent_access);
    let locale = move || t.with(|t| t.locale().html_lang().to_owned());
    let act = move |name: &'static str, params: Value| {
        spawn_local(async move {
            let _ = core::action(name, params).await;
            refresh();
        });
    };
    let approved = Memo::new(move |_| clients.with(|c| c.iter().filter(|c| c.approved).count()));

    view! {
        <div class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-3)">
            <div class="wm-setting" style="flex-wrap: wrap">
                <div class="wm-setting__text" style="flex: 1 1 15rem">
                    <span class="wm-text-subheading">{move || t.with(|t| t.get("ag-master"))}</span>
                    <span class="wm-setting__desc">{move || t.with(|t| t.get("ag-master-d"))}</span>
                </div>
                <Switch label=Signal::derive(move || t.with(|t| t.get("ag-master"))) on=on
                    on_toggle=Callback::new(move |v| store.change(json!({ "agent_access": v }))) />
            </div>
            {move || if on.get() {
                view! {
                    <div style="display: flex; flex-wrap: wrap; align-items: center; gap: var(--wm-space-2)">
                        <span class="wm-status-dot"></span>
                        <span style="font-weight: 600">{t.with(|t| t.get("ag-st-on"))}</span>
                        <span style="color: var(--wm-text-secondary)">{t.with(|t| tr(t, "ag-st-on-d", &[("n", &approved.get().to_string())]))}</span>
                    </div>
                }.into_any()
            } else {
                view! {
                    <div style="display: flex; flex-direction: column; gap: var(--wm-space-1)">
                        <span style="font-weight: 600">{t.with(|t| t.get("ag-st-off"))}</span>
                        <span style="color: var(--wm-text-secondary)">{t.with(|t| t.get("ag-st-off-d"))}</span>
                        <span class="wm-text-small" style="color: var(--wm-text-muted)">{t.with(|t| t.get("ag-off-tip"))}</span>
                    </div>
                }.into_any()
            }}
        </div>
        <Show when=move || on.get()>
            <div class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-4)">
                <h2 class="wm-card__title">{move || t.with(|t| t.get("ag-connect"))}</h2>
                <div style="display: flex; flex-direction: column; gap: var(--wm-space-2)">
                    <div style="font-weight: 600">{move || t.with(|t| t.get("ag-c-ai"))}</div>
                    <div class="wm-text-small" style="color: var(--wm-text-secondary)">{move || t.with(|t| t.get("ag-c-ai-d"))}</div>
                    <CopyBlock text=MCP_SNIPPET t=t />
                </div>
                <div style="display: flex; flex-direction: column; gap: var(--wm-space-2)">
                    <div style="font-weight: 600">{move || t.with(|t| t.get("ag-c-cli"))}</div>
                    <div class="wm-text-small" style="color: var(--wm-text-secondary)">{move || t.with(|t| t.get("ag-c-cli-d"))}</div>
                    <CopyBlock text=CLI_SNIPPET t=t />
                </div>
            </div>
            <div class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-3)">
                <h2 class="wm-card__title">{move || t.with(|t| t.get("ag-approved"))}</h2>
                <div class="wm-table-wrap"><table class="wm-table">
                    <thead><tr>
                        <th>{move || t.with(|t| t.get("ag-th-app"))}</th>
                        <th>{move || t.with(|t| t.get("ag-th-may"))}</th>
                        <th>{move || t.with(|t| t.get("ag-th-last"))}</th>
                        <th><span class="wm-sr-only">{move || t.with(|t| t.get("models-col-actions"))}</span></th>
                    </tr></thead>
                    <tbody>{move || clients.get().into_iter().map(|c| {
                        let (id1, id2, id3) = (c.id.clone(), c.id.clone(), c.id.clone());
                        let read = c.allow_read;
                        view! { <tr>
                            <td><div style="font-weight: 600">{c.name.clone()}</div><div class="wm-mono wm-text-caption" style="color: var(--wm-text-muted)">{c.path.clone()}</div></td>
                            <td style="color: var(--wm-text-secondary)">{
                                if c.approved {
                                    view! {
                                        <div style="display: flex; align-items: center; gap: var(--wm-space-2)">
                                            <Switch label=Signal::derive(move || t.with(|t| t.get("ag-read-label"))) on=Signal::derive(move || read)
                                                on_toggle=Callback::new(move |v| act("agent_client_approve", json!({ "id": id1.clone(), "allow_read": v }))) />
                                            <span>{t.with(|t| t.get(if read { "ag-may-read" } else { "ag-may-ask" }))}</span>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! { <span class="wm-badge wm-badge--warning">{t.with(|t| t.get("ag-waiting"))}</span> }.into_any()
                                }
                            }</td>
                            <td style="color: var(--wm-text-secondary); white-space: nowrap">{match c.last_used { Some(ts) => when(ts, &locale()), None => t.with(|t| t.get("ag-never")) }}</td>
                            <td style="text-align: right; white-space: nowrap">
                                {(!c.approved).then(|| view! { <button type="button" class="wm-btn wm-btn--sm wm-btn--primary" on:click=move |_| act("agent_client_approve", json!({ "id": id2.clone(), "allow_read": false }))>{t.with(|t| t.get("ag-approve"))}</button> })}
                                " "
                                <button type="button" class="wm-btn wm-btn--sm wm-btn--danger" on:click=move |_| act("agent_client_remove", json!({ "id": id3.clone() }))>{t.with(|t| t.get("ag-remove"))}</button>
                            </td>
                        </tr> }
                    }).collect_view()}</tbody>
                </table></div>
                <p class="wm-text-small" style="margin: 0; color: var(--wm-text-muted)">{move || t.with(|t| t.get("ag-approved-n"))}</p>
            </div>
            <div class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-3)">
                <div style="display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--wm-space-2)">
                    <h2 class="wm-card__title" style="margin: 0">{move || t.with(|t| t.get("ag-activity"))}</h2>
                    <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| act("agent_activity_clear", Value::Null)>{move || t.with(|t| t.get("ag-clear"))}</button>
                </div>
                <div class="wm-table-wrap"><table class="wm-table">
                    <thead><tr>
                        <th>{move || t.with(|t| t.get("ag-th-time"))}</th>
                        <th>{move || t.with(|t| t.get("ag-th-app"))}</th>
                        <th>{move || t.with(|t| t.get("ag-th-action"))}</th>
                        <th>{move || t.with(|t| t.get("ag-th-result"))}</th>
                    </tr></thead>
                    <tbody>{move || activity.get().into_iter().map(|a| {
                        let ok = a.result == "OK";
                        view! { <tr>
                            <td style="white-space: nowrap; color: var(--wm-text-secondary)">{when(a.at, &locale())}</td>
                            <td>{a.client.clone()}</td>
                            <td class="wm-mono">{a.action.clone()}</td>
                            <td><span class=if ok { "wm-badge wm-badge--success" } else { "wm-badge wm-badge--warning" }>{a.result.clone()}</span></td>
                        </tr> }
                    }).collect_view()}</tbody>
                </table></div>
                {move || activity.with(|a| a.is_empty()).then(|| view! { <p class="wm-text-small" style="margin: 0; color: var(--wm-text-muted)">{t.with(|t| t.get("ag-act-empty"))}</p> })}
                <p class="wm-text-small" style="margin: 0; color: var(--wm-text-muted)">{move || t.with(|t| t.get("ag-act-note"))}</p>
            </div>
        </Show>
    }
}

#[component]
pub fn SettingsScreen(
    store: Store,
    t: Memo<Strings>,
    tab: RwSignal<Tab>,
    on_wiped: Callback<()>,
) -> impl IntoView {
    let confirm_wipe = RwSignal::new(false);
    let status = RwSignal::new(None::<AgentStatus>);
    if core::available() {
        let alive = core::Alive::new();
        spawn_local(async move {
            if let Ok(v) = core::action("agent_status", Value::Null).await {
                if alive.ok() {
                    status.set(serde_json::from_value(v).ok());
                }
            }
        });
    }
    let s = move |k: &'static str| Signal::derive(move || t.with(|t| t.get(k)));
    // What the last update check found, or why it failed, shown under the switch (FR-SET-08).
    let upd = RwSignal::new(None::<UpdateStatus>);
    Effect::new(move |_| {
        if store.settings.get().update_check && core::available() {
            spawn_local(async move {
                if let Ok(v) = core::action("update_status", Value::Null).await {
                    let _ = upd.try_set(serde_json::from_value(v).ok());
                }
            });
        } else {
            upd.set(None);
        }
    });
    let update_desc = Signal::derive(move || {
        t.with(|t| {
            let base = t.get("set-update-d");
            match upd.get() {
                Some(u) if u.error.is_some() => {
                    format!(
                        "{base} {}",
                        tr(t, "update-failed", &[("why", &u.error.unwrap_or_default())])
                    )
                }
                Some(u) if u.latest.is_some() && !u.available => {
                    // "Newest" names the version running: the answer on file may be an older release.
                    format!("{base} {}", tr(t, "update-ok", &[("v", &u.current)]))
                }
                _ => base,
            }
        })
    });
    let theme = Signal::derive(move || store.settings.get().theme);
    let locale = Signal::derive(move || store.settings.get().locale);
    let nav = move |which: Tab, icon: Icon, key: &'static str| {
        view! {
            <a href="#" class="wm-nav-item" aria-current=move || (tab.get() == which).then_some("page")
                style=move || if tab.get() == which { "color: var(--wm-text-primary); background: var(--wm-bg-subtle)" } else { "color: var(--wm-text-secondary)" }
                on:click=move |ev| { ev.prevent_default(); tab.set(which); }>
                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(icon, 20)></span>
                {move || t.with(|t| t.get(key))}
            </a>
        }
    };
    view! {
        <header class="wm-main__header">
            <h1 class="wm-text-title" style="margin: 0">{move || t.with(|t| t.get("set-title"))}</h1>
        </header>
        <div class="wm-main__body" style="display: flex; flex-wrap: wrap; gap: var(--wm-space-6); align-items: flex-start">
            <nav aria-label=move || t.with(|t| t.get("set-title")) style="flex: 1 1 12rem; max-width: 14rem; display: flex; flex-direction: column; gap: 2px">
                {nav(Tab::General, Icon::Settings, "set-sn-general")}
                {nav(Tab::Privacy, Icon::Lock, "set-sn-privacy")}
                {nav(Tab::Shortcuts, Icon::Keyboard, "set-sn-shortcuts")}
                {nav(Tab::Agents, Icon::Plug, "set-sn-agents")}
                {nav(Tab::About, Icon::Info, "set-sn-about")}
            </nav>
            <div style="flex: 999 1 30rem; min-width: 0; max-width: 47rem; display: flex; flex-direction: column; gap: var(--wm-space-4)">
                {move || match tab.get() {
                    Tab::General => view! {
                        <div class="wm-card">
                            <h2 class="wm-card__title">{move || t.with(|t| t.get("settings-appearance"))}</h2>
                            <Setting title=s("set-theme") desc=s("set-theme-d")>
                                <Segmented label=s("set-theme")
                                    options=vec![(Theme::Light, s("theme-light")), (Theme::Dark, s("theme-dark")), (Theme::System, s("theme-system"))]
                                    value=theme on_pick=Callback::new(move |v: Theme| store.change(json!({ "theme": v }))) />
                            </Setting>
                            <Setting title=s("language") desc=s("set-lang-d")>
                                <Segmented label=s("language")
                                    options=vec![(Locale::En, s("lang-name-en")), (Locale::Vi, s("lang-name-vi"))]
                                    value=locale on_pick=Callback::new(move |v: Locale| store.change(json!({ "locale": v }))) />
                            </Setting>
                        </div>
                        {move || status.get().map(|st| view! {
                            <div class="wm-card">
                                <h2 class="wm-card__title">{t.with(|t| t.get("settings-general"))}</h2>
                                <Setting title=s("set-login") desc=s("set-login-d")>
                                    <Switch label=s("set-login") on=Signal::derive(move || store.settings.get().open_at_login)
                                        on_toggle=Callback::new(move |v| store.change(json!({ "open_at_login": v }))) />
                                </Setting>
                                <Setting title=s("set-tray") desc=s("set-tray-d")>
                                    <Switch label=s("set-tray") on=Signal::derive(move || store.settings.get().menu_bar)
                                        on_toggle=Callback::new(move |v| store.change(json!({ "menu_bar": v }))) />
                                </Setting>
                                <Setting title=s("set-data") desc=Signal::derive(move || st.data_dir.clone()) mono=true><span></span></Setting>
                            </div>
                        })}
                    }.into_any(),
                    Tab::Privacy => view! {
                        <div class="wm-card">
                            <h2 class="wm-card__title">{move || t.with(|t| t.get("settings-privacy"))}</h2>
                            <Setting title=s("set-strict") desc=s("set-strict-d")>
                                <Switch label=s("set-strict") on=Signal::derive(move || store.settings.get().strict_default)
                                    on_toggle=Callback::new(move |v| store.change(json!({ "strict_default": v }))) />
                            </Setting>
                            <Setting title=s("set-careful") desc=s("set-careful-d")>
                                <Switch label=s("set-careful") on=Signal::derive(move || store.settings.get().careful)
                                    on_toggle=Callback::new(move |v| store.change(json!({ "careful": v }))) />
                            </Setting>
                            <Setting title=s("set-net") desc=s("set-net-d")>
                                <Switch label=s("set-net") on=Signal::derive(move || store.settings.get().network_allowed)
                                    on_toggle=Callback::new(move |v| store.change(json!({ "network_allowed": v }))) />
                            </Setting>
                            <Setting title=s("set-update") desc=update_desc>
                                <Switch label=s("set-update") on=Signal::derive(move || store.settings.get().update_check)
                                    on_toggle=Callback::new(move |v| store.change(json!({ "update_check": v }))) />
                            </Setting>
                            <Setting title=s("set-api") desc=s("set-api-d")>
                                <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| tab.set(Tab::Agents)>
                                    {move || t.with(|t| t.get("set-api-btn"))}
                                </button>
                            </Setting>
                        </div>
                        <div class="wm-card" style="display: flex; flex-wrap: wrap; gap: var(--wm-space-3); align-items: center; justify-content: space-between">
                            <div>
                                <div style="font-weight: 500">{move || t.with(|t| t.get("set-wipe"))}</div>
                                <div class="wm-text-small" style="color: var(--wm-text-muted)">{move || t.with(|t| t.get("set-wipe-d"))}</div>
                            </div>
                            <button type="button" class="wm-btn wm-btn--danger" on:click=move |_| confirm_wipe.set(true)>
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Trash, 18)></span>
                                {move || t.with(|t| t.get("set-wipe-btn"))}
                            </button>
                        </div>
                    }.into_any(),
                    Tab::Shortcuts => view! {
                        <div class="wm-card" style="padding: 0; overflow: hidden"><table class="wm-table">
                            <thead><tr><th>{move || t.with(|t| t.get("sc-action"))}</th><th style="text-align: right">{move || t.with(|t| t.get("sc-keys"))}</th></tr></thead>
                            <tbody>{[
                                ("sc-new", &["⌘", "N"][..]), ("sc-search", &["⌘", "F"][..]), ("sc-switch", &["⌘", "1–9"][..]),
                                ("sc-next-cite", &["⌘", "]"][..]), ("sc-open-cite", &["⌘", "↵"][..]), ("sc-sidebar", &["⌘", "\\"][..]),
                                ("sc-anywhere", &["⌥", "Space"][..]), ("sc-settings", &["⌘", ","][..]),
                            ].into_iter().map(|(label, keys)| view! {
                                <tr>
                                    <td>{move || t.with(|t| t.get(label))}</td>
                                    <td style="text-align: right">{keys.iter().map(|k| view! { <span class="wm-kbd">{*k}</span>" " }).collect_view()}</td>
                                </tr>
                            }).collect_view()}</tbody>
                        </table></div>
                    }.into_any(),
                    Tab::Agents => view! { <Agents store=store t=t /> }.into_any(),
                    Tab::About => view! {
                        <div class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-4); align-items: flex-start">
                            <span class="wm-sidebar__mark" aria-hidden="true" inner_html=crate::OWL></span>
                            <div>
                                <div class="wm-text-title">"WiseMann"</div>
                                <div style="color: var(--wm-text-secondary)">{move || t.with(|t| tr(t, "set-about-ver", &[("v", env!("CARGO_PKG_VERSION"))]))}</div>
                            </div>
                            <p style="margin: 0; max-width: 35rem; color: var(--wm-text-secondary)">{move || t.with(|t| t.get("set-about-body"))}</p>
                            <crate::brand::CraftMannBadge t=t />
                            <p class="wm-text-caption" style="margin: 0; color: var(--wm-text-muted)">{move || t.with(|t| t.get("set-about-oss"))}</p>
                            <div style="display: flex; flex-wrap: wrap; gap: var(--wm-space-3)">
                            <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| {
                                spawn_local(async move { let _ = core::command("open_licenses", Value::Null).await; });
                            }>
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::FileText, 16)></span>
                                {move || t.with(|t| t.get("set-about-licences"))}
                            </button>
                            <button type="button" class="wm-btn wm-btn--sm" on:click=move |_| {
                                spawn_local(async move { let _ = core::command("open_feedback", Value::Null).await; });
                            }>
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Message, 16)></span>
                                {move || t.with(|t| t.get("set-about-feedback"))}
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ExternalLink, 14)></span>
                            </button>
                            </div>
                        </div>
                    }.into_any(),
                }}
            </div>
        </div>
        <Show when=move || confirm_wipe.get()>
            <div class="wm-scrim" style="z-index: 50">
                <div class="wm-dialog" role="dialog" aria-modal="true" aria-labelledby="wipe-title">
                    <h2 id="wipe-title" class="wm-dialog__title">{move || t.with(|t| t.get("set-wipe-title"))}</h2>
                    <p style="margin: 0; color: var(--wm-text-secondary)">{move || t.with(|t| t.get("set-wipe-body"))}</p>
                    <div class="wm-dialog__actions">
                        <button type="button" class="wm-btn" on:click=move |_| confirm_wipe.set(false)>{move || t.with(|t| t.get("action-cancel"))}</button>
                        <button type="button" class="wm-btn wm-btn--danger" on:click=move |_| {
                            confirm_wipe.set(false);
                            spawn_local(async move {
                                if core::action("data_wipe", Value::Null).await.is_ok() {
                                    on_wiped.run(());
                                }
                            });
                        }>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Trash, 18)></span>
                            {move || t.with(|t| t.get("set-wipe-btn"))}
                        </button>
                    </div>
                </div>
            </div>
        </Show>
    }
}
