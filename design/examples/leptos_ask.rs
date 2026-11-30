//! Example: the Ask screen's answer + composer in Leptos 0.7, using WiseMann classes.
//! Strings come from Fluent (`t!` here stands for your fluent-templates macro).
use leptos::prelude::*;

use crate::design::icons::{icon_svg, Icon};

#[derive(Clone)]
pub struct Citation { pub n: u32, pub file: String, pub loc: String }

#[component]
pub fn Answer(text: Vec<(String, Vec<u32>)>, searched: u32, busy: ReadSignal<bool>) -> impl IntoView {
    view! {
        <article class="wm-answer" aria-busy=move || busy.get().to_string() aria-live="polite">
            <div class="wm-answer__body">
                {text.into_iter().map(|(sentence, cites)| view! {
                    <p>
                        {sentence}
                        {cites.into_iter().map(|n| view! {
                            <a class="wm-citation" href=format!("#source-{n}") aria-label=format!("Source {n}")>{n}</a>
                        }).collect_view()}
                    </p>
                }).collect_view()}
            </div>
            <div class="wm-answer__meta">{t!("ask-searched", count = searched)}</div>
            <div class="wm-btn-group">
                <button class="wm-btn wm-btn--sm">
                    <span inner_html=icon_svg(Icon::Compare, 16)></span>{t!("ask-compare")}
                </button>
                <button class="wm-btn wm-btn--sm">
                    <span inner_html=icon_svg(Icon::Download, 16)></span>{t!("ask-export")}
                </button>
            </div>
        </article>
    }
}

#[component]
pub fn Composer(collection: String, on_ask: Callback<String>) -> impl IntoView {
    let (q, set_q) = signal(String::new());
    view! {
        <form class="wm-composer" on:submit=move |ev| { ev.prevent_default(); on_ask.run(q.get()); set_q.set(String::new()); }>
            <label for="ask" class="wm-sr-only">{t!("ask-placeholder", collection = collection.clone())}</label>
            <textarea id="ask" rows="1" placeholder=t!("ask-placeholder", collection = collection)
                prop:value=q on:input=move |ev| set_q.set(event_target_value(&ev))></textarea>
            <button type="submit" class="wm-btn wm-btn--primary wm-btn--lg">{t!("ask-send")}</button>
        </form>
    }
}
