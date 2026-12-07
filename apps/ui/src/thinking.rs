//! The card shown while an answer is being made (design: "Thinking states"). One card moves through the
//! real stages of the pipeline (waking the model, searching, reading, writing) and is then replaced by the
//! answer. Stages come from the core (`ask-progress` events); nothing here runs on a timer of its own,
//! except the rules that keep the card calm: nothing for the first 300 ms, and every stage stays at least
//! 600 ms so labels do not flicker.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};
use wm_i18n::Strings;

const OWL: &str = include_str!("owl-anim.svg");
/// Nothing is shown before this, so fast answers never flash a loader.
const QUIET_MS: i32 = 300;
/// A stage stays on screen at least this long.
const MIN_STAGE_MS: f64 = 600.0;
/// A note appears when no text has come after this long, and a hint about a smaller model after the second.
const SLOW_S: u32 = 10;
const VERY_SLOW_S: u32 = 30;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Kind {
    /// Sent, nothing reported yet.
    #[default]
    Starting,
    Warming,
    Searching,
    Reading,
    Writing,
    Verifying,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Stage {
    pub kind: Kind,
    pub documents: usize,
    pub passages: usize,
    pub files: Vec<String>,
}

/// The live stage of the question being answered, with the calm-timing rules applied.
#[derive(Clone, Copy)]
pub struct Progress {
    pub stage: RwSignal<Stage>,
    /// The kind most recently asked for (it may still be waiting for its 600 ms turn).
    queued: RwSignal<Kind>,
    next_at: RwSignal<f64>,
    started: RwSignal<f64>,
    generation: RwSignal<u32>,
}

fn now() -> f64 {
    js_sys::Date::now()
}

impl Progress {
    pub fn new() -> Progress {
        Progress {
            stage: RwSignal::new(Stage::default()),
            queued: RwSignal::new(Kind::Starting),
            next_at: RwSignal::new(0.0),
            started: RwSignal::new(now()),
            generation: RwSignal::new(0),
        }
    }

    /// A new question starts.
    pub fn reset(&self) {
        self.generation.update(|g| *g += 1);
        self.stage.set(Stage::default());
        self.queued.set(Kind::Starting);
        self.next_at.set(0.0);
        self.started.set(now());
    }

    pub fn started_at(&self) -> f64 {
        self.started.get_untracked()
    }

    /// Show `next` as soon as the stage before it has had its 600 ms.
    pub fn push(&self, next: Stage) {
        if self.queued.get_untracked() == next.kind {
            // Same stage again (more detail): update in place.
            if self.stage.with_untracked(|s| s.kind) == next.kind {
                self.stage.set(next);
                return;
            }
        }
        self.queued.set(next.kind);
        let (t, wait) = {
            let t = now();
            let at = self.next_at.get_untracked().max(t);
            self.next_at.set(at + MIN_STAGE_MS);
            (t, at - t)
        };
        let _ = t;
        let (stage, generation, mine) =
            (self.stage, self.generation, self.generation.get_untracked());
        if wait < 1.0 {
            stage.set(next);
        } else {
            spawn_local(async move {
                core::sleep(wait as i32).await;
                // The screen may be gone by now (the user opened History mid-answer): `try_*` is a no-op then.
                if generation.try_get_untracked() == Some(mine) {
                    stage.try_set(next);
                }
            });
        }
    }

    /// An `ask-progress` phase event: `data` is `{"phase": "...", ...details}`.
    pub fn phase(&self, data: &str) {
        let v: Value = serde_json::from_str(data).unwrap_or(Value::Null);
        let num = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
        let kind = match v.get("phase").and_then(Value::as_str) {
            Some("warming") => Kind::Warming,
            Some("searching") => Kind::Searching,
            Some("reading") => Kind::Reading,
            Some("verifying") => Kind::Verifying,
            _ => return,
        };
        let files = v
            .get("files")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        self.push(Stage {
            kind,
            documents: num("documents"),
            passages: num("passages"),
            files,
        });
    }

    /// The first visible words of the answer have arrived.
    pub fn writing(&self) {
        if !matches!(self.queued.get_untracked(), Kind::Writing | Kind::Verifying) {
            let keep = self.stage.get_untracked();
            self.push(Stage {
                kind: Kind::Writing,
                ..keep
            });
        }
    }
}

fn label_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Starting | Kind::Searching => "think-search",
        Kind::Warming => "think-warm",
        Kind::Reading => "think-read",
        Kind::Writing => "think-writing",
        Kind::Verifying => "ask-checking",
    }
}

fn step_index(kind: Kind) -> Option<usize> {
    match kind {
        Kind::Warming => None,
        Kind::Starting | Kind::Searching => Some(0),
        Kind::Reading => Some(1),
        Kind::Writing | Kind::Verifying => Some(2),
    }
}

/// The card. `draft` is the visible text so far; when it has words the card is the start of the answer.
#[component]
pub fn ThinkingCard(
    progress: Progress,
    #[prop(into)] draft: Signal<String>,
    t: Memo<Strings>,
    on_stop: Callback<()>,
    on_models: Callback<()>,
) -> impl IntoView {
    let shown = RwSignal::new(false);
    let elapsed = RwSignal::new(0u32);
    let alive = Arc::new(AtomicBool::new(true));
    {
        let live = alive.clone();
        spawn_local(async move {
            core::sleep(QUIET_MS).await;
            if live.load(Ordering::Relaxed) {
                shown.set(true);
            }
        });
    }
    {
        let live = alive.clone();
        spawn_local(async move {
            while live.load(Ordering::Relaxed) {
                core::sleep(1000).await;
                // Look again after the wait: the card (or the whole Ask screen) may have gone meanwhile.
                if !live.load(Ordering::Relaxed) {
                    break;
                }
                elapsed.set(((now() - progress.started_at()) / 1000.0) as u32);
            }
        });
    }
    on_cleanup(move || alive.store(false, Ordering::Relaxed));

    let stage = progress.stage;
    let kind = move || stage.with(|s| s.kind);
    let has_text = move || draft.with(|d| !d.trim().is_empty());
    let answering = move || has_text() && matches!(kind(), Kind::Writing | Kind::Verifying);
    let slow = move || elapsed.get() >= SLOW_S && !has_text();
    let very_slow = move || elapsed.get() >= VERY_SLOW_S;
    let phase_class = move || match kind() {
        Kind::Warming => "wmt-ph-warmup",
        Kind::Starting | Kind::Searching => "wmt-ph-search",
        Kind::Reading if slow() => "wmt-ph-slow",
        Kind::Reading => "wmt-ph-read",
        Kind::Writing | Kind::Verifying => "wmt-ph-write",
    };
    let label = move || {
        let s = stage.get();
        t.with(|t| match s.kind {
            Kind::Reading => tr(t, "think-read", &[("k", &s.passages.to_string())]),
            k => t.get(label_key(k)),
        })
    };
    let detail = move || {
        let s = stage.get();
        t.with(|t| match s.kind {
            Kind::Warming => t.get("think-warm-d"),
            Kind::Starting | Kind::Searching if s.documents > 0 => {
                tr(t, "think-search-d", &[("n", &s.documents.to_string())])
            }
            Kind::Reading => tr(t, "think-read-d", &[("n", &s.documents.to_string())]),
            _ => String::new(),
        })
    };
    // Announced once per stage, without the changing numbers.
    let announce = move || {
        t.with(|t| match kind() {
            Kind::Reading => t.get("think-read-sr"),
            k => t.get(label_key(k)),
        })
    };

    view! {
        <Show when=move || shown.get()>
            <article class=move || format!("wm-answer wmt-card {}", phase_class()) aria-busy="true">
                <span class="wm-sr-only" aria-live="polite">{announce}</span>
                {move || if answering() {
                    view! {
                        <div class="wmt-head wmt-in">
                            <span class="wmt-owl-s" aria-hidden="true" inner_html=OWL></span>
                            <span class="wmt-name">{move || t.with(|t| t.get("app-name"))}</span>
                            <span class="wmt-meta">{move || t.with(|t| t.get(if kind() == Kind::Verifying { "ask-checking" } else { "think-writing" }))}</span>
                            <span style="flex: 1"></span>
                            <button type="button" class="wm-btn wm-btn--sm" aria-label=move || t.with(|t| t.get("think-stop-aria")) on:click=move |_| on_stop.run(())>
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Stop, 16)></span>
                                {move || t.with(|t| t.get("ask-stop"))}
                            </button>
                        </div>
                        <div class="wm-answer__body"><p>{move || draft.get()}<span class="wmt-caret" aria-hidden="true"></span></p></div>
                    }.into_any()
                } else {
                    view! {
                        <div class="wmt-top">
                            <span class="wmt-owl-l" aria-hidden="true" inner_html=OWL></span>
                            <div class="wmt-text">
                                <div class="wmt-label">{label}<span aria-hidden="true"><span class="wmt-dot">.</span><span class="wmt-dot">.</span><span class="wmt-dot">.</span></span></div>
                                <div class="wmt-detail">{detail}</div>
                            </div>
                            <button type="button" class="wm-btn wm-btn--sm" aria-label=move || t.with(|t| t.get("think-stop-aria")) on:click=move |_| on_stop.run(())>
                                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Stop, 16)></span>
                                {move || t.with(|t| t.get("ask-stop"))}
                            </button>
                        </div>
                        <Show when=move || kind() == Kind::Warming>
                            <div class="wmt-load" role="progressbar" aria-label=move || t.with(|t| t.get("think-warm"))><div class="wmt-load__bar"></div></div>
                        </Show>
                        <Show when=move || kind() == Kind::Reading>
                            <ul class="wmt-chips">
                                {move || stage.with(|s| s.files.clone()).into_iter().enumerate().map(|(i, name)| view! {
                                    <li class="wmt-chip wmt-in" style=format!("animation-delay: {}ms", i * 140)>
                                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::File, 14)></span>{name}
                                    </li>
                                }).collect_view()}
                            </ul>
                        </Show>
                        <Show when=slow>
                            <div class="wmt-slow wmt-in">
                                <span>{move || t.with(|t| t.get("think-slow"))}</span>
                                <span class="wm-mono wmt-elapsed">{move || t.with(|t| tr(t, "think-elapsed", &[("s", &elapsed.get().to_string())]))}</span>
                                <Show when=very_slow>
                                    <a href="#" class="wmt-link" on:click=move |ev| { ev.prevent_default(); on_models.run(()); }>{move || t.with(|t| t.get("think-slow-link"))}</a>
                                </Show>
                            </div>
                        </Show>
                        <Show when=move || kind() != Kind::Warming>
                            <ol class="wmt-steps" aria-hidden="true">
                                {[("think-s1", 0usize), ("think-s2", 1), ("think-s3", 2)].into_iter().map(|(key, i)| {
                                    let state = move || match step_index(kind()) {
                                        Some(a) if i < a => "done",
                                        Some(a) if i == a => "active",
                                        _ => "todo",
                                    };
                                    view! {
                                        <li class=move || format!("wmt-step wmt-step--{}", state())>
                                            <span class="wmt-step__mark">
                                                {move || (state() == "done").then(|| view! { <span class="wm-icon" inner_html=icon_svg(Icon::Check, 12)></span> })}
                                                {move || (state() == "active").then(|| view! { <span class="wmt-active-dot"></span> })}
                                            </span>
                                            {move || t.with(|t| t.get(key))}
                                        </li>
                                    }
                                }).collect_view()}
                            </ol>
                        </Show>
                    }.into_any()
                }}
            </article>
        </Show>
    }
}
