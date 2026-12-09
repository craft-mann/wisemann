//! The in-app document viewer (0.2): a large overlay over the Ask screen that opens a cited file at the cited
//! page with the passage marked. PDFs are drawn by PDF.js (`viewer/viewer.js`, offline, bytes from the app);
//! every other file type shows the whole text of the file (read again by the app) scrolled to the cited passage,
//! which is marked; if that text cannot be read, or the file changed, the cited passage with its location. See `docs/development/viewer-spike.md`.

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wm_i18n::Strings;
use wm_types::ErrorCode;

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "wmViewer"], js_name = open, catch)]
    async fn pdf_open(
        host: &web_sys::HtmlElement,
        bytes: &js_sys::Uint8Array,
        page: u32,
        quote: &str,
        scale: f64,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = ["window", "wmViewer"], js_name = show, catch)]
    async fn pdf_show(
        host: &web_sys::HtmlElement,
        page: u32,
        quote: &str,
        scale: f64,
    ) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = ["window", "wmViewer"], js_name = close, catch)]
    async fn pdf_close() -> Result<JsValue, JsValue>;
}

/// What to show: one cited passage in one file.
#[derive(Clone, PartialEq)]
pub struct ViewTarget {
    pub passage_id: String,
    pub path: String,
    pub file_name: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    /// The whole passage, shown for files the viewer cannot draw.
    pub passage: String,
    /// The cited part of the passage: what gets marked on the page.
    pub quote: String,
    pub file_changed: bool,
    /// The text was recognised from a scan: the header says so.
    pub recognised: bool,
}

#[derive(Clone, PartialEq)]
enum State {
    Loading,
    Pdf {
        pages: u32,
        marked: bool,
        has_text: bool,
    },
    /// A file the viewer does not draw (or one that changed, or whose text could not be read again): the cited
    /// passage and its location.
    Text,
    /// The whole text of the file, scrolled to the cited passage.
    Doc(Box<wm_types::DocumentText>),
    Failed(&'static str),
}

const ZOOM_STEP: f64 = 0.25;

fn field(v: &JsValue, name: &str) -> Option<JsValue> {
    js_sys::Reflect::get(v, &JsValue::from_str(name)).ok()
}

fn summary(v: &JsValue) -> State {
    State::Pdf {
        pages: field(v, "pages").and_then(|x| x.as_f64()).unwrap_or(1.0) as u32,
        marked: field(v, "found").and_then(|x| x.as_bool()).unwrap_or(false),
        has_text: field(v, "has_text")
            .and_then(|x| x.as_bool())
            .unwrap_or(true),
    }
}

fn is_pdf(name: &str) -> bool {
    name.to_lowercase().ends_with(".pdf")
}

/// The file's text, block by block, with the cited passage marked. The first block that holds the mark gets the
/// id the viewer scrolls to.
fn doc_blocks(d: &wm_types::DocumentText) -> Vec<AnyView> {
    let (ms, me) = (d.mark_start, d.mark_end);
    let mut first = true;
    d.blocks
        .iter()
        .map(|b| {
            let len = b.text.chars().count();
            let (from, to) = (ms.max(b.start), me.min(b.start + len));
            let hit = from < to;
            let id = (hit && std::mem::take(&mut first)).then_some("wm-view-mark");
            let (a, z) = (from.saturating_sub(b.start), to.saturating_sub(b.start));
            if b.markdown {
                let html = crate::md::render(&b.text, if hit { (a, z) } else { (0, 0) });
                view! { <div id=id class="wm-md" inner_html=html></div> }.into_any()
            } else if hit {
                let cut = |n: usize| b.text.char_indices().nth(n).map_or(b.text.len(), |(i, _)| i);
                let (ia, iz) = (cut(a), cut(z.min(len)));
                view! {
                    <p id=id class="wm-viewer__para">
                        {b.text[..ia].to_owned()}<mark>{b.text[ia..iz].to_owned()}</mark>{b.text[iz..].to_owned()}
                    </p>
                }
                .into_any()
            } else {
                view! { <p class="wm-viewer__para">{b.text.clone()}</p> }.into_any()
            }
        })
        .collect()
}

#[component]
pub fn Viewer(target: RwSignal<Option<ViewTarget>>, t: Memo<Strings>) -> impl IntoView {
    let host = NodeRef::<leptos::html::Div>::new();
    let state = RwSignal::new(State::Loading);
    let page = RwSignal::new(1u32);
    let zoom = RwSignal::new(1.0f64);
    // The element that had focus before the viewer opened: it gets focus back on close.
    let opener = StoredValue::new_local(None::<web_sys::HtmlElement>);
    // A load or page change that ends after the viewer was closed, switched to another file or removed with its
    // screen must not write the state: `current(n)` after every `await`.
    let latest = core::Latest::new();

    let quote =
        move || target.with_untracked(|t| t.as_ref().map(|t| t.quote.clone()).unwrap_or_default());

    // A new target: reset, then load.
    let loading = latest.clone();
    Effect::new(move |_| {
        let latest = loading.clone();
        let Some(tg) = target.get() else {
            latest.cancel();
            return;
        };
        let mine = latest.start();
        opener.set_value(
            web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.active_element())
                .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()),
        );
        state.set(State::Loading);
        page.set(tg.page.unwrap_or(1));
        zoom.set(1.0);
        if tg.file_changed {
            state.set(State::Text);
            return;
        }
        if !is_pdf(&tg.file_name) {
            spawn_local(async move {
                let loaded = core::document_text(&tg.passage_id).await;
                if !latest.current(mine) {
                    return;
                }
                match loaded {
                    Ok(d) if !d.changed && !d.blocks.is_empty() => {
                        state.set(State::Doc(Box::new(d)));
                        // Let the text mount, then bring the cited passage into view.
                        core::sleep(30).await;
                        if !latest.current(mine) {
                            return;
                        }
                        if let Some(el) = web_sys::window()
                            .and_then(|w| w.document())
                            .and_then(|d| d.get_element_by_id("wm-view-mark"))
                        {
                            let o = web_sys::ScrollIntoViewOptions::new();
                            o.set_block(web_sys::ScrollLogicalPosition::Center);
                            el.scroll_into_view_with_scroll_into_view_options(&o);
                        }
                    }
                    _ => state.set(State::Text),
                }
            });
            return;
        }
        spawn_local(async move {
            // Let the overlay mount so the page host exists.
            core::sleep(30).await;
            if !latest.current(mine) {
                return;
            }
            let Some(el) = host.get_untracked() else {
                return;
            };
            let bytes = core::document_bytes(&tg.path).await;
            if !latest.current(mine) {
                return;
            }
            let bytes = match bytes {
                Ok(b) => b,
                Err(e) => {
                    state.set(State::Failed(match e.code {
                        ErrorCode::NotFound => "view-error-missing",
                        ErrorCode::InvalidInput => "view-error-large",
                        _ => "view-error",
                    }));
                    return;
                }
            };
            let opened = pdf_open(&el, &bytes, tg.page.unwrap_or(1), &tg.quote, 1.0).await;
            if !latest.current(mine) {
                return;
            }
            match opened {
                Ok(v) => state.set(summary(&v)),
                Err(_) => state.set(State::Failed("view-error")),
            }
        });
    });

    // Another page or zoom of the loaded PDF. Quick clicks on next/previous start several draws: the last one counts.
    let paging = latest.clone();
    Effect::new(move |_| {
        let latest = paging.clone();
        let (p, z) = (page.get(), zoom.get());
        if !matches!(state.get_untracked(), State::Pdf { .. }) {
            return;
        }
        let q = quote();
        let mine = latest.start();
        spawn_local(async move {
            if !latest.current(mine) {
                return;
            }
            let Some(el) = host.get_untracked() else {
                return;
            };
            // The mark belongs to the cited page only.
            let on_cited = target.with_untracked(|t| t.as_ref().and_then(|t| t.page)) == Some(p);
            let shown = pdf_show(&el, p, if on_cited { &q } else { "" }, z).await;
            if let (true, Ok(v)) = (latest.current(mine), shown) {
                state.set(summary(&v));
            }
        });
    });

    let close = move || {
        target.set(None);
        spawn_local(async {
            let _ = pdf_close().await;
        });
        if let Some(el) = opener.get_value() {
            let _ = el.focus();
        }
    };
    let pages = move || match state.get() {
        State::Pdf { pages, .. } => pages,
        _ => 1,
    };
    let go = move |delta: i32| {
        let n = (page.get_untracked() as i32 + delta).clamp(1, pages() as i32) as u32;
        page.set(n);
    };
    // The listener lives on `window`, so it must be removed with the screen: left in place, every key press
    // after the Ask screen is rebuilt runs it against signals that no longer exist and panics.
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if target.with_untracked(|t| t.is_none()) {
            return;
        }
        match ev.key().as_str() {
            "Escape" => close(),
            "ArrowLeft" | "PageUp" => go(-1),
            "ArrowRight" | "PageDown" => go(1),
            _ => {}
        }
    });
    on_cleanup(move || keys.remove());

    move || {
        let tg = target.get()?;
        let loc = match (tg.page, tg.section.clone()) {
            (Some(p), _) => t.with(|t| tr(t, "source-page", &[("page", &p.to_string())])),
            (None, Some(s)) => s,
            _ => String::new(),
        };
        let loc = t.with(|t| crate::ask::with_scan(loc, tg.recognised, t));
        let path = tg.path.clone();
        let passage = tg.passage.clone();
        let file_name = tg.file_name.clone();
        let status = move || match state.get() {
            State::Loading => t.with(|t| t.get("view-loading")),
            State::Pdf { marked: true, .. } => t.with(|t| t.get("view-marked")),
            State::Pdf {
                has_text: false, ..
            } => t.with(|t| t.get("view-picture")),
            State::Pdf { .. } => t.with(|t| t.get("view-not-marked")),
            State::Text | State::Doc(_) => String::new(),
            State::Failed(key) => t.with(|t| t.get(key)),
        };
        Some(view! {
            <div class="wm-scrim wm-viewer-scrim" on:click=move |_| close()>
                <section class="wm-viewer" role="dialog" aria-modal="true" aria-label=move || t.with(|t| t.get("view-aria"))
                    on:click=|ev| ev.stop_propagation()>
                    <header class="wm-viewer__bar">
                        <div class="wm-viewer__title">
                            <strong>{file_name}</strong>
                            <span class="wm-text-small" style="color: var(--wm-text-secondary)">{loc}</span>
                        </div>
                        <div class="wm-btn-group" style="align-items: center">
                            {move || matches!(state.get(), State::Pdf { .. }).then(|| view! {
                                <button type="button" class="wm-btn wm-btn--sm" disabled={move || page.get() <= 1}
                                    aria-label=move || t.with(|t| t.get("view-prev")) on:click=move |_| go(-1)>
                                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ChevronLeft, 16)></span>
                                </button>
                                <span class="wm-text-small" aria-live="polite">
                                    {move || t.with(|t| tr(t, "view-page", &[("page", &page.get().to_string()), ("pages", &pages().to_string())]))}
                                </span>
                                <button type="button" class="wm-btn wm-btn--sm" disabled={move || page.get() >= pages()}
                                    aria-label=move || t.with(|t| t.get("view-next")) on:click=move |_| go(1)>
                                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ChevronRight, 16)></span>
                                </button>
                                <button type="button" class="wm-btn wm-btn--sm" disabled={move || zoom.get() <= 0.5}
                                    aria-label=move || t.with(|t| t.get("view-zoom-out")) on:click=move |_| zoom.update(|z| *z = (*z - ZOOM_STEP).max(0.5))>
                                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Minus, 16)></span>
                                </button>
                                <button type="button" class="wm-btn wm-btn--sm" disabled={move || zoom.get() >= 3.0}
                                    aria-label=move || t.with(|t| t.get("view-zoom-in")) on:click=move |_| zoom.update(|z| *z = (*z + ZOOM_STEP).min(3.0))>
                                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Plus, 16)></span>
                                </button>
                            })}
                            <button type="button" class="wm-btn wm-btn--sm" on:click={
                                let path = path.clone();
                                move |_| {
                                    let path = path.clone();
                                    spawn_local(async move {
                                        let _ = core::command("open_path", serde_json::json!({ "path": path })).await;
                                    });
                                }
                            }>
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ExternalLink, 16)></span>
                                {move || t.with(|t| t.get("view-open-default"))}
                            </button>
                            <button type="button" class="wm-btn wm-btn--sm" aria-label=move || t.with(|t| t.get("view-close")) on:click=move |_| close()>
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::X, 16)></span>
                            </button>
                        </div>
                    </header>
                    <div class="wm-viewer__status wm-text-small" role="status">{status}</div>
                    <div class="wm-viewer__body">
                        {move || matches!(state.get(), State::Text | State::Failed(_)).then(|| view! {
                            <div class="wm-viewer__text">
                                {if crate::md::is_markdown(&tg.file_name) {
                                    view! { <div class="wm-md" inner_html=crate::md::render(&passage, (0, 0))></div> }.into_any()
                                } else {
                                    view! { <p><mark>{passage.clone()}</mark></p> }.into_any()
                                }}
                                {tg.file_changed.then(|| view! { <p class="wm-text-small">{move || t.with(|t| t.get("source-file-changed"))}</p> })}
                            </div>
                        })}
                        {move || match state.get() {
                            State::Doc(d) => Some(view! { <div class="wm-viewer__text wm-viewer__doc">{doc_blocks(&d)}</div> }),
                            _ => None,
                        }}
                        <div node_ref=host class="wm-viewer__pages"></div>
                    </div>
                </section>
            </div>
        })
    }
}
