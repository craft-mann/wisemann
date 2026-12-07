//! The collection screen (spec 03 "Collections", FR-COL-01..07): sources, files, indexing progress,
//! unreadable files, re-index, delete. Every button is a core action; the folder picker is the only
//! UI-only helper and it just returns paths.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use wm_i18n::Strings;
use wm_types::{Collection, FileInfo, Source};

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};
use crate::settings::{Setting, Switch};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Sources,
    Files,
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// (problem key, fix key, badge class) for a file that could not be indexed.
fn problem(f: &FileInfo) -> (&'static str, &'static str, &'static str) {
    match (f.status.as_str(), f.error_code.as_deref()) {
        (_, Some("PDF_ENCRYPTED")) => (
            "col-p-encrypted",
            "col-f-encrypted",
            "wm-badge wm-badge--danger",
        ),
        (_, Some("FILE_LOCKED")) => ("col-p-locked", "col-f-locked", "wm-badge wm-badge--warning"),
        ("unsupported", _) => ("col-p-unsupported", "col-f-unsupported", "wm-badge"),
        ("needs_ocr", _) => ("col-p-ocr", "col-f-ocr", "wm-badge wm-badge--warning"),
        _ => ("col-p-failed", "col-f-failed", "wm-badge wm-badge--danger"),
    }
}

#[component]
pub fn CollectionScreen(
    collection: Collection,
    collections: RwSignal<Vec<Collection>>,
    t: Memo<Strings>,
    on_back: Callback<()>,
    on_deleted: Callback<()>,
) -> impl IntoView {
    let id = collection.id.clone();
    let name = collection.name.clone();
    let sources = RwSignal::new(Vec::<Source>::new());
    let files = RwSignal::new(Vec::<FileInfo>::new());
    let tab = RwSignal::new(Tab::Sources);
    let menu_open = RwSignal::new(false);
    let add_open = RwSignal::new(false);
    let confirm_delete = RwSignal::new(false);
    let renaming = RwSignal::new(false);
    let new_name = RwSignal::new(String::new());
    let rename_failed = RwSignal::new(false);
    let error = RwSignal::new(None::<&'static str>);
    let alive = core::Alive::new();

    let refresh = {
        let id = id.clone();
        let alive = alive.clone();
        move || {
            if !core::available() {
                return;
            }
            let (id, alive) = (id.clone(), alive.clone());
            spawn_local(async move {
                if let Ok(v) = core::action("collection_list", Value::Null).await {
                    if let Ok(l) = serde_json::from_value(v) {
                        collections.set(l);
                    }
                }
                if let Ok(v) = core::action("source_list", json!({ "collection": id })).await {
                    if let (true, Ok(l)) = (alive.ok(), serde_json::from_value(v)) {
                        sources.set(l);
                    }
                }
                if let Ok(v) = core::action("collection_files", json!({ "collection": id })).await {
                    if let (true, Ok(l)) = (alive.ok(), serde_json::from_value(v)) {
                        files.set(l);
                    }
                }
            });
        }
    };
    refresh();
    if !core::available() && crate::query("demo").is_some() {
        let src = |id: &str, path: &str, kind: &str| Source {
            id: id.into(),
            collection_id: collection.id.clone(),
            path: path.into(),
            kind: kind.into(),
            recursive: true,
            watching: kind == "folder",
        };
        let file = |i: u32, src: &str, name: &str, status: &str, err: Option<&str>| FileInfo {
            id: format!("f{i}"),
            source_id: src.into(),
            path: format!("/Users/demo/Documents/{name}"),
            mime: "application/pdf".into(),
            size: 1000,
            status: status.into(),
            error_code: err.map(Into::into),
            pages: Some(3),
            passages: 12,
            indexed_at: Some(0),
        };
        sources.set(vec![
            src("s1", "~/Documents/Legal/Contracts", "folder"),
            src("s2", "~/Documents/Legal/Amendments", "folder"),
            src("s3", "~/Documents/Playbook_Liability_v3.docx", "file"),
        ]);
        files.set(vec![
            file(1, "s1", "Northwind_MSA.pdf", "ok", None),
            file(
                2,
                "s1",
                "Initech_MSA_signed.pdf",
                "failed",
                Some("PDF_ENCRYPTED"),
            ),
            file(3, "s1", "Umbrella_SOW.docx", "failed", Some("FILE_LOCKED")),
            file(4, "s2", "Amendment_2025.pdf", "indexing", None),
            file(5, "s3", "Playbook_Liability_v3.docx", "needs_ocr", None),
        ]);
        if crate::query("many").is_some() {
            // Dev aid: a long file list, to check that nothing above it gets squeezed.
            files.update(|f| {
                for i in 0..80 {
                    f.push(file(
                        100 + i,
                        "s1",
                        &format!("Candidate_{i}.docx"),
                        "ok",
                        None,
                    ));
                }
            });
        }
        if crate::query("tick").is_some() {
            // Dev aid: touch the lists every second, like the real refresh poll does.
            set_interval(
                move || {
                    files.update(|_| ());
                    sources.update(|_| ());
                },
                std::time::Duration::from_secs(1),
            );
        }
    }
    // Indexing progress and the file watcher change things behind our back: poll.
    let handle =
        set_interval_with_handle(refresh.clone(), std::time::Duration::from_millis(1500)).ok();
    on_cleanup(move || {
        if let Some(h) = handle {
            h.clear();
        }
    });

    let add = {
        let id = id.clone();
        let refresh = refresh.clone();
        let alive = alive.clone();
        move |folder: bool| {
            add_open.set(false);
            let (id, alive) = (id.clone(), alive.clone());
            let refresh = refresh.clone();
            spawn_local(async move {
                for path in core::pick_paths(folder).await {
                    let added = core::action(
                        "source_add",
                        json!({ "collection": id, "path": path, "recursive": true }),
                    )
                    .await;
                    if added.is_err() && alive.ok() {
                        error.set(Some("col-add-error"));
                    }
                }
                if alive.ok() {
                    refresh();
                }
            });
        }
    };
    let add_folder = add.clone();
    let add_files = add;

    let reindex = {
        let id = id.clone();
        let refresh = refresh.clone();
        let alive = alive.clone();
        move |_| {
            let (id, refresh, alive) = (id.clone(), refresh.clone(), alive.clone());
            spawn_local(async move {
                let _ = core::action("collection_reindex", json!({ "collection": id })).await;
                // Show the progress card now instead of at the next poll.
                if alive.ok() {
                    refresh();
                }
            });
        }
    };
    let delete = {
        let id = id.clone();
        let alive = alive.clone();
        move |_| {
            let (id, alive) = (id.clone(), alive.clone());
            spawn_local(async move {
                if core::action("collection_delete", json!({ "collection": id }))
                    .await
                    .is_ok()
                {
                    if let Ok(v) = core::action("collection_list", Value::Null).await {
                        if let Ok(l) = serde_json::from_value(v) {
                            collections.set(l);
                        }
                    }
                    // Only if the user is still on this collection: otherwise they went elsewhere meanwhile.
                    if alive.ok() {
                        on_deleted.run(());
                    }
                }
            });
        }
    };
    let remove_source = move |sid: String| {
        spawn_local(async move {
            let _ = core::action("source_remove", json!({ "id": sid })).await;
        });
    };

    let live = {
        let id = id.clone();
        move || collections.with(|c| c.iter().find(|c| c.id == id).cloned())
    };
    // Copyable handles for the new controls (closures that are moved into several views cannot be reused).
    let live_m = Memo::new({
        let live = live.clone();
        move |_| live()
    });
    let id_sv = StoredValue::new(id.clone());
    let alive_sv = StoredValue::new(alive.clone());
    let refresh_cb = Callback::new({
        let r = refresh.clone();
        move |_: ()| r()
    });
    let stats = {
        let live = live.clone();
        move || live().map(|c| c.stats).unwrap_or_default()
    };

    let source_row = move |s: Source| {
        let sid = s.id.clone();
        let mine = move |status: &[&str]| {
            files.with(|f| {
                f.iter()
                    .filter(|f| f.source_id == sid && status.contains(&f.status.as_str()))
                    .count()
            })
        };
        let sid2 = s.id.clone();
        let total = move || files.with(|f| f.iter().filter(|f| f.source_id == sid2).count());
        let sid3 = s.id.clone();
        let is_folder = s.kind == "folder";
        let recursive = s.recursive;
        let watching = s.watching;
        let path = s.path.clone();
        view! {
            <tr>
                <td>
                    {if is_folder {
                        view! { <div class="wm-mono" style="font-weight: 500">{path.clone()}</div> }.into_any()
                    } else {
                        view! { <div style="font-weight: 500">{file_name(&path).to_owned()}</div> }.into_any()
                    }}
                    <div class="wm-text-caption" style="color: var(--wm-text-muted)">
                        {move || t.with(|t| t.get(match (is_folder, recursive) { (true, true) => "col-folder", (true, false) => "col-folder-flat", _ => "col-single" }))}
                    </div>
                </td>
                <td>{total}</td>
                <td>{move || t.with(|t| t.get(if watching { "col-on" } else { "col-off" }))}</td>
                <td>{move || {
                    let busy = mine(&["queued", "indexing"]);
                    let ocr = mine(&["needs_ocr"]);
                    if busy > 0 {
                        view! { <span class="wm-badge wm-badge--accent">{t.with(|t| t.get("col-updating"))}</span> }.into_any()
                    } else if ocr > 0 {
                        view! { <span class="wm-badge wm-badge--warning">{t.with(|t| tr(t, "col-needs-ocr", &[("n", &ocr.to_string())]))}</span> }.into_any()
                    } else {
                        view! { <span class="wm-badge wm-badge--success">{t.with(|t| t.get("col-uptodate"))}</span> }.into_any()
                    }
                }}</td>
                <td><button type="button" class="wm-btn wm-btn--sm" on:click=move |_| remove_source(sid3.clone())>{move || t.with(|t| t.get("col-remove-source"))}</button></td>
            </tr>
        }
    };

    let problems = move || {
        files.with(|f| {
            f.iter()
                .filter(|f| matches!(f.status.as_str(), "failed" | "unsupported" | "needs_ocr"))
                .cloned()
                .collect::<Vec<_>>()
        })
    };

    view! {
        <header class="wm-main__header">
            <div>
                <a href="#" class="wm-text-small" style="display: inline-flex; gap: var(--wm-space-1); align-items: center"
                    on:click=move |ev| { ev.prevent_default(); on_back.run(()); }>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ArrowLeft, 16)></span>
                    {move || t.with(|t| t.get("col-back"))}
                </a>
                <h1 class="wm-text-title" style="margin: var(--wm-space-1) 0 0">{
                    let name = name.clone();
                    move || live_m.get().map(|c| c.name).unwrap_or_else(|| name.clone())
                }</h1>
                <p style="margin: 2px 0 0; color: var(--wm-text-secondary)">
                    {let stats = stats.clone(); move || { let s = stats(); t.with(|t| tr(t, "col-meta", &[("files", &s.files.to_string()), ("passages", &s.passages.to_string())])) }}
                </p>
            </div>
            <div class="wm-btn-group" style="position: relative">
                <button type="button" class="wm-btn" aria-haspopup="menu" aria-expanded=move || menu_open.get().to_string()
                    on:click=move |_| { menu_open.update(|v| *v = !*v); add_open.set(false); }>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::More, 18)></span>
                    {move || t.with(|t| t.get("col-more"))}
                </button>
                <button type="button" class="wm-btn" on:click=reindex>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Refresh, 18)></span>
                    {move || t.with(|t| t.get("col-reindex"))}
                </button>
                <button type="button" class="wm-btn wm-btn--primary" aria-haspopup="menu" aria-expanded=move || add_open.get().to_string()
                    on:click=move |_| { add_open.update(|v| *v = !*v); menu_open.set(false); }>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::FolderPlus, 18)></span>
                    {move || t.with(|t| t.get("col-add"))}
                </button>
                <Show when=move || menu_open.get()>
                    <div class="wm-menu" role="menu" style="position: absolute; right: 0; top: 100%; z-index: 20">
                        <button type="button" role="menuitem" class="wm-menu__item"
                            on:click={
                                move |_| {
                                    new_name.set(live_m.get_untracked().map(|c| c.name).unwrap_or_default());
                                    rename_failed.set(false);
                                    menu_open.set(false);
                                    renaming.set(true);
                                }
                            }>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Edit, 18)></span>
                            {move || t.with(|t| t.get("col-rename"))}
                        </button>
                        <button type="button" role="menuitem" class="wm-menu__item wm-menu__item--danger"
                            on:click=move |_| { menu_open.set(false); confirm_delete.set(true); }>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Trash, 18)></span>
                            {move || t.with(|t| t.get("col-del-menu"))}
                        </button>
                    </div>
                </Show>
                <Show when=move || add_open.get()>
                    <div class="wm-menu" role="menu" style="position: absolute; right: 0; top: 100%; z-index: 20">
                        <button type="button" role="menuitem" class="wm-menu__item" on:click={ let f = add_folder.clone(); move |_| f(true) }>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Folder, 18)></span>
                            {move || t.with(|t| t.get("col-add-folder"))}
                        </button>
                        <button type="button" role="menuitem" class="wm-menu__item" on:click={ let f = add_files.clone(); move |_| f(false) }>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::File, 18)></span>
                            {move || t.with(|t| t.get("col-add-files"))}
                        </button>
                    </div>
                </Show>
            </div>
        </header>
        <div class="wm-main__body" style="display: flex; flex-direction: column; gap: var(--wm-space-5)">
            {move || error.get().map(|k| view! {
                <div class="wm-banner wm-banner--danger">
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::XCircle, 20)></span>
                    <div class="wm-banner__body">{t.with(|t| t.get(k))}</div>
                    <button type="button" class="wm-btn wm-btn--sm wm-btn--ghost" aria-label="OK" on:click=move |_| error.set(None)>
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::X, 16)></span>
                    </button>
                </div>
            })}
            <div class="wm-tabs" role="tablist">
                <button type="button" class="wm-tab" role="tab" aria-selected=move || (tab.get() == Tab::Sources).to_string() on:click=move |_| tab.set(Tab::Sources)>{move || t.with(|t| t.get("col-tab-sources"))}</button>
                <button type="button" class="wm-tab" role="tab" aria-selected=move || (tab.get() == Tab::Files).to_string() on:click=move |_| tab.set(Tab::Files)>{move || t.with(|t| t.get("col-tab-files"))}</button>
            </div>
            {let stats = stats.clone(); move || {
                let s = stats();
                (s.pending > 0).then(|| {
                    let done = s.files.saturating_sub(s.pending);
                    let pct = (done * 100).checked_div(s.files).unwrap_or(0);
                    view! {
                        <div class="wm-card wm-card--compact" style="display: flex; flex-direction: column; gap: var(--wm-space-2)">
                            <div style="display: flex; flex-wrap: wrap; justify-content: space-between; gap: var(--wm-space-2)">
                                <span style="font-weight: 600">{t.with(|t| tr(t, "col-indexing", &[("n", &s.pending.to_string())]))}</span>
                                <span class="wm-text-small" style="color: var(--wm-text-secondary); overflow-wrap: anywhere">{
                                    let now = files.with(|f| f.iter().find(|f| f.status == "indexing").map(|f| file_name(&f.path).to_owned()));
                                    let progress = t.with(|t| tr(t, "col-progress", &[("done", &done.to_string()), ("total", &s.files.to_string())]));
                                    match now { Some(n) => format!("{n} · {progress}"), None => progress }
                                }</span>
                            </div>
                            <div class="wm-progress" role="progressbar" aria-valuenow=pct.to_string() aria-valuemin="0" aria-valuemax="100">
                                <div class="wm-progress__bar" style=format!("width: {pct}%")></div>
                            </div>
                        </div>
                    }
                })
            }}
            {move || {
                let bad = problems();
                (!bad.is_empty()).then(|| {
                    let total = files.with(|f| f.len());
                    let (n, m) = (bad.len(), total - bad.len());
                    view! {
                        <div class="wm-banner wm-banner--danger">
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::XCircle, 20)></span>
                            <div class="wm-banner__body">
                                <div class="wm-banner__title">{t.with(|t| tr(t, "col-err-title", &[("n", &n.to_string())]))}</div>
                                {t.with(|t| tr(t, "col-err-body", &[("m", &m.to_string())]))}
                            </div>
                        </div>
                        <div class="wm-table-wrap"><table class="wm-table">
                            <thead><tr>
                                <th>{t.with(|t| t.get("col-file"))}</th>
                                <th>{t.with(|t| t.get("col-problem"))}</th>
                                <th>{t.with(|t| t.get("col-fix"))}</th>
                            </tr></thead>
                            <tbody>{bad.into_iter().map(|f| {
                                let (p, fix, class) = problem(&f);
                                view! { <tr>
                                    <td>{file_name(&f.path).to_owned()}</td>
                                    <td><span class=class>{t.with(|t| t.get(p))}</span></td>
                                    <td class="wm-text-small" style="color: var(--wm-text-secondary)">{t.with(|t| t.get(fix))}</td>
                                </tr> }
                            }).collect_view()}</tbody>
                        </table></div>
                    }
                })
            }}
            {move || match tab.get() {
                Tab::Sources => view! {
                    <div class="wm-table-wrap"><table class="wm-table">
                        <thead><tr>
                            <th>{move || t.with(|t| t.get("col-location"))}</th>
                            <th>{move || t.with(|t| t.get("col-files"))}</th>
                            <th>{move || t.with(|t| t.get("col-watching"))}</th>
                            <th>{move || t.with(|t| t.get("col-status"))}</th>
                            <th><span class="wm-sr-only">{move || t.with(|t| t.get("models-col-actions"))}</span></th>
                        </tr></thead>
                        <tbody>{move || sources.get().into_iter().map(source_row).collect_view()}</tbody>
                    </table></div>
                    {move || sources.with(|s| s.is_empty()).then(|| view! { <p class="wm-text-small" style="color: var(--wm-text-secondary)">{t.with(|t| t.get("col-no-sources"))}</p> })}
                }.into_any(),
                Tab::Files => view! {
                    <div class="wm-table-wrap"><table class="wm-table">
                        <thead><tr>
                            <th>{move || t.with(|t| t.get("col-file"))}</th>
                            <th>{move || t.with(|t| t.get("col-status"))}</th>
                        </tr></thead>
                        <tbody>{move || files.get().into_iter().map(|f| {
                            let (label, class) = match f.status.as_str() {
                                "ok" => ("col-uptodate", "wm-badge wm-badge--success"),
                                "queued" | "indexing" => ("col-updating", "wm-badge wm-badge--accent"),
                                _ => (problem(&f).0, problem(&f).2),
                            };
                            view! { <tr>
                                <td><div style="font-weight: 500">{file_name(&f.path).to_owned()}</div><div class="wm-mono wm-text-caption" style="color: var(--wm-text-muted)">{f.path.clone()}</div></td>
                                <td><span class=class>{t.with(|t| t.get(label))}</span></td>
                            </tr> }
                        }).collect_view()}</tbody>
                    </table></div>
                }.into_any(),
            }}
            <div class="wm-card wm-card--compact">
                <Setting title=Signal::derive(move || t.with(|t| t.get("col-strict"))) desc=Signal::derive(move || t.with(|t| t.get("col-strict-d")))>
                    <Switch label=Signal::derive(move || t.with(|t| t.get("col-strict")))
                        on=Signal::derive(move || live_m.get().is_none_or(|c| c.strict_citations))
                        on_toggle=Callback::new(move |v: bool| {
                            let id = id_sv.get_value();
                            let alive = alive_sv.get_value();
                            spawn_local(async move {
                                let _ = core::action("collection_strict", json!({ "collection": id, "strict": v })).await;
                                if alive.ok() {
                                    refresh_cb.run(());
                                }
                            });
                        }) />
                </Setting>
            </div>
        </div>
        <Show when=move || renaming.get()>
            <div class="wm-scrim" style="z-index: 50">
                <div class="wm-dialog" role="dialog" aria-modal="true" aria-labelledby="rename-title">
                    <h2 id="rename-title" class="wm-dialog__title">{move || t.with(|t| t.get("col-rename-title"))}</h2>
                    <div class="wm-field">
                        <label class="wm-field__label wm-sr-only" for="rename-input">{move || t.with(|t| t.get("col-new-name"))}</label>
                        <input id="rename-input" class="wm-input" aria-invalid=move || rename_failed.get().to_string()
                            prop:value=move || new_name.get()
                            on:input=move |ev| { new_name.set(event_target_value(&ev)); rename_failed.set(false); } />
                        {move || rename_failed.get().then(|| view! { <span class="wm-field__error">{t.with(|t| t.get("col-rename-error"))}</span> })}
                    </div>
                    <div class="wm-dialog__actions">
                        <button type="button" class="wm-btn" on:click=move |_| renaming.set(false)>{move || t.with(|t| t.get("action-cancel"))}</button>
                        <button type="button" class="wm-btn wm-btn--primary" disabled=move || new_name.with(|n| n.trim().is_empty()) on:click=move |_| {
                            let id = id_sv.get_value();
                            let name = new_name.get_untracked();
                            let alive = alive_sv.get_value();
                            spawn_local(async move {
                                let done = core::action("collection_rename", json!({ "collection": id, "name": name })).await.is_ok();
                                if !alive.ok() {
                                    return;
                                }
                                if done {
                                    renaming.set(false);
                                    refresh_cb.run(());
                                } else {
                                    rename_failed.set(true);
                                }
                            });
                        }>{move || t.with(|t| t.get("col-rename-btn"))}</button>
                    </div>
                </div>
            </div>
        </Show>
        <Show when=move || confirm_delete.get()>
            <div class="wm-scrim" style="z-index: 50">
                <div class="wm-dialog" role="dialog" aria-modal="true" aria-labelledby="del-title">
                    <h2 id="del-title" class="wm-dialog__title">{
                        let name = name.clone();
                        move || t.with(|t| tr(t, "col-del-title", &[("name", &name)]))
                    }</h2>
                    <p style="margin: 0; color: var(--wm-text-secondary)">{move || t.with(|t| t.get("col-del-body"))}</p>
                    <div class="wm-dialog__actions">
                        <button type="button" class="wm-btn" on:click=move |_| confirm_delete.set(false)>{move || t.with(|t| t.get("action-cancel"))}</button>
                        <button type="button" class="wm-btn wm-btn--danger" on:click=delete.clone()>
                            <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Trash, 18)></span>
                            {move || t.with(|t| t.get("col-del-btn"))}
                        </button>
                    </div>
                </div>
            </div>
        </Show>
    }
}

/// The "New collection" dialog: a name, then a folder (optional) picked with the system picker.
#[component]
pub fn NewCollection(
    t: Memo<Strings>,
    collections: RwSignal<Vec<Collection>>,
    on_close: Callback<()>,
    on_created: Callback<String>,
) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let failed = RwSignal::new(false);
    // Disposed with the dialog: `try_get_value` is `None` once it has been closed.
    let alive = StoredValue::new(());
    let create = move || {
        let n = name.get_untracked().trim().to_owned();
        if n.is_empty() {
            return;
        }
        spawn_local(async move {
            match core::action("collection_create", json!({ "name": n })).await {
                Ok(_) => {
                    if let Ok(v) = core::action("collection_list", Value::Null).await {
                        if let Ok(l) = serde_json::from_value::<Vec<Collection>>(v) {
                            let id = l.iter().find(|c| c.name == n).map(|c| c.id.clone());
                            collections.set(l);
                            // The dialog may have been closed meanwhile; then do not jump to the new collection.
                            if let (true, Some(id)) = (alive.try_get_value().is_some(), id) {
                                on_created.run(id);
                            }
                        }
                    }
                }
                Err(_) => {
                    if alive.try_get_value().is_some() {
                        failed.set(true);
                    }
                }
            }
        });
    };
    let create2 = create;
    view! {
        <div class="wm-scrim" style="z-index: 50">
            <div class="wm-dialog" role="dialog" aria-modal="true" aria-labelledby="new-title">
                <h2 id="new-title" class="wm-dialog__title">{move || t.with(|t| t.get("col-new-title"))}</h2>
                <div class="wm-field">
                    <label class="wm-field__label" for="new-name">{move || t.with(|t| t.get("col-new-name"))}</label>
                    <input id="new-name" class="wm-input" autofocus aria-invalid=move || failed.get().to_string()
                        prop:value=move || name.get()
                        on:input=move |ev| { name.set(event_target_value(&ev)); failed.set(false); }
                        on:keydown=move |ev| if ev.key() == "Enter" { create() } />
                    {move || failed.get().then(|| view! { <span class="wm-field__error">{t.with(|t| t.get("col-create-error"))}</span> })}
                </div>
                <div class="wm-dialog__actions">
                    <button type="button" class="wm-btn" on:click=move |_| on_close.run(())>{move || t.with(|t| t.get("action-cancel"))}</button>
                    <button type="button" class="wm-btn wm-btn--primary" disabled=move || name.with(|n| n.trim().is_empty()) on:click=move |_| create2()>
                        {move || t.with(|t| t.get("col-create"))}
                    </button>
                </div>
            </div>
        </div>
    }
}
