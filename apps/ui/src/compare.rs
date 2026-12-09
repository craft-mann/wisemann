//! The Compare screen (spec 03, FR-CMP-01/02), following the "Compare" artboard: the passages an answer cited
//! in columns, a one-line summary, and an aspect table whose cells each come from their own passage. Text a
//! later document removes is shown struck through with that citation. Everything shown was checked against
//! its passage by the core; this screen only draws it.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use wm_i18n::Strings;
use wm_types::{CompareColumn, Comparison};

use crate::answer::{excerpt, segments, Seg};
use crate::ask::tr;
use crate::core;
use crate::icons::{icon_svg, Icon};

fn demo() -> Comparison {
    use wm_types::{CompareCell, CompareRow};
    let col =
        |n: u32, file: &str, loc: Option<u32>, text: &str, a: u32, b: u32, sup: Option<u32>| {
            CompareColumn {
                n,
                passage_id: format!("p{n}"),
                file_name: file.into(),
                page: loc,
                section: None,
                text: text.into(),
                span_start: a,
                span_end: b,
                superseded_by: sup,
                recognised: false,
            }
        };
    let cell = |n: u32, t: &str| CompareCell { n, text: t.into() };
    Comparison {
        message_id: "demo".into(),
        title: "Compare liability clauses".into(),
        summary: "Both remove the liability cap, for different reasons: Acme excludes data-protection losses [1]; Northwind deleted its only cap in 2025 [2][3].".into(),
        columns: vec![
            col(1, "Acme_Supply_2024.pdf", Some(14), "9.2 The limitations in clause 9.1 shall not apply to losses arising from a breach of the data protection obligations, which shall be recoverable in full.", 50, 117, None),
            col(2, "Northwind_SaaS_Terms.docx", None, "12.4 Each party's total liability shall not exceed the fees paid in the 12 months before the claim.", 0, 0, Some(3)),
            col(3, "Northwind_Amendment_2025.pdf", Some(1), "Amendment, March 2025. Clause 12.4 of the Terms is deleted in its entirety.", 30, 74, None),
        ],
        rows: vec![
            CompareRow { aspect: "General cap".into(), cells: vec![cell(1, "12 months' fees"), cell(2, "Fees paid in the 12 months before the claim")] },
            CompareRow { aspect: "Data-protection losses".into(), cells: vec![cell(1, "Uncapped")] },
            CompareRow { aspect: "Last changed".into(), cells: vec![cell(3, "March 2025")] },
        ],
        removed: 1,
        model_id: Some("demo".into()),
        latency_ms: 0,
    }
}

/// A short column label from a file name: "Acme_Supply_2024.pdf" becomes "Acme Supply 2024".
fn stem(file_name: &str) -> String {
    let base = file_name.rsplit_once('.').map_or(file_name, |(b, _)| b);
    base.replace(['_', '-'], " ")
}

fn markdown(c: &Comparison, untitled: &str) -> String {
    let mut out = format!(
        "# {}\n\n",
        if c.title.is_empty() {
            untitled
        } else {
            &c.title
        }
    );
    if !c.summary.is_empty() {
        out.push_str(&format!("{}\n\n", c.summary));
    }
    let heads: Vec<String> = c
        .columns
        .iter()
        .map(|col| format!("[{}] {}", col.n, stem(&col.file_name)))
        .collect();
    if !c.rows.is_empty() {
        out.push_str(&format!(
            "| Aspect | {} |\n| --- |{}\n",
            heads.join(" | "),
            " --- |".repeat(heads.len())
        ));
        for r in &c.rows {
            let cells: Vec<String> = c
                .columns
                .iter()
                .map(|col| {
                    r.cells
                        .iter()
                        .find(|x| x.n == col.n)
                        .map_or("—".to_owned(), |x| x.text.replace('|', "\\|"))
                })
                .collect();
            out.push_str(&format!(
                "| {} | {} |\n",
                r.aspect.replace('|', "\\|"),
                cells.join(" | ")
            ));
        }
        out.push('\n');
    }
    for col in &c.columns {
        let loc = match (col.page, col.section.as_deref()) {
            (Some(p), _) => format!(", page {p}"),
            (None, Some(s)) => format!(", {s}"),
            _ => String::new(),
        };
        let quote = col
            .text
            .lines()
            .map(|l| format!("> {l}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (open, close) = if col.superseded_by.is_some() {
            ("~~", "~~")
        } else {
            ("", "")
        };
        out.push_str(&format!(
            "**[{}] {}{}**\n\n{open}{quote}{close}\n\n",
            col.n, col.file_name, loc
        ));
    }
    out.trim_end().to_owned() + "\n"
}

#[component]
pub fn CompareScreen(message: String, t: Memo<Strings>, on_back: Callback<()>) -> impl IntoView {
    let result = RwSignal::new(None::<Result<Comparison, ()>>);
    let copied = RwSignal::new(false);
    let alive = core::Alive::new();
    if core::available() {
        let alive = alive.clone();
        spawn_local(async move {
            let r = core::action("compare", json!({ "message": message })).await;
            if !alive.ok() {
                return;
            }
            result.set(Some(
                r.ok()
                    .and_then(|v| serde_json::from_value::<Comparison>(v).ok())
                    .ok_or(()),
            ));
        });
    } else if crate::query("demo").is_some() {
        let alive = alive.clone();
        spawn_local(async move {
            core::sleep(900).await;
            if !alive.ok() {
                return;
            }
            result.set(Some(Ok(demo())));
        });
    }
    let export = move |_| {
        let Some(Ok(c)) = result.get_untracked() else {
            return;
        };
        let md = t.with_untracked(|t| markdown(&c, &t.get("cmp-title-default")));
        let alive = alive.clone();
        spawn_local(async move {
            if core::save_text("comparison.md", &md).await && alive.ok() {
                copied.set(true);
            }
        });
    };

    view! {
        <header class="wm-main__header">
            <div>
                <a href="#" class="wm-text-small" style="display: inline-flex; gap: var(--wm-space-1); align-items: center"
                    on:click=move |ev| { ev.prevent_default(); on_back.run(()); }>
                    <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::ArrowLeft, 16)></span>
                    {move || t.with(|t| t.get("cmp-back"))}
                </a>
                <h1 class="wm-text-title" style="margin: var(--wm-space-1) 0 0">
                    {move || match result.get() {
                        Some(Ok(c)) if !c.title.is_empty() => c.title,
                        _ => t.with(|t| t.get("cmp-title-default")),
                    }}
                </h1>
            </div>
            <div class="wm-btn-group">
                <button type="button" class="wm-btn wm-btn--sm" disabled=move || !matches!(result.get(), Some(Ok(_))) on:click=export>
                    <span class="wm-icon" aria-hidden="true" inner_html=move || icon_svg(if copied.get() { Icon::Check } else { Icon::Copy }, 16)></span>
                    {move || t.with(|t| t.get(if copied.get() { "ask-saved" } else { "cmp-export" }))}
                </button>
            </div>
        </header>
        <div class="wm-main__body" style="display: flex; flex-direction: column; gap: var(--wm-space-5)">
            {move || match result.get() {
                None => view! {
                    <div style="display: flex; align-items: center; gap: var(--wm-space-3); color: var(--wm-text-secondary)" aria-busy="true" aria-live="polite">
                        <span class="wm-owl-thinking" aria-hidden="true" inner_html=crate::OWL></span>
                        <span>{t.with(|t| t.get("cmp-loading"))}</span>
                    </div>
                }.into_any(),
                Some(Err(())) => view! {
                    <div class="wm-banner wm-banner--danger" role="alert">
                        <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::XCircle, 20)></span>
                        <div class="wm-banner__body">{t.with(|t| t.get("cmp-error"))}</div>
                    </div>
                }.into_any(),
                Some(Ok(c)) => view! { <Ready c=c t=t /> }.into_any(),
            }}
        </div>
    }
}

#[component]
fn Ready(c: Comparison, t: Memo<Strings>) -> impl IntoView {
    let cols = c.columns.clone();
    let summary = segments(&c.summary);
    view! {
        {(!c.summary.is_empty()).then(|| view! {
            <div class="wm-banner">
                <span class="wm-icon" aria-hidden="true" inner_html=icon_svg(Icon::Info, 20)></span>
                <div class="wm-banner__body">
                    {summary.into_iter().map(|s| match s {
                        Seg::Text(x) => view! { {x} }.into_any(),
                        Seg::Cite(n) => view! { <span class="wm-citation">{n}</span> }.into_any(),
                    }).collect_view()}
                </div>
            </div>
        })}
        <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr)); gap: var(--wm-space-4)">
            {cols.clone().into_iter().map(|col| {
                let loc = match (col.page, col.section.clone()) {
                    (Some(p), _) => t.with(|t| tr(t, "source-page", &[("page", &p.to_string())])),
                    (None, Some(s)) => s,
                    _ => String::new(),
                };
                let loc = t.with(|t| crate::ask::with_scan(loc, col.recognised, t));
                let body = if let Some(by) = col.superseded_by {
                    view! {
                        <div style="font-size: 15px; line-height: 26px"><del style="color: var(--wm-danger)">{col.text.clone()}</del><br />
                        <span class="wm-badge wm-badge--danger" style="margin-top: var(--wm-space-2)">{t.with(|t| tr(t, "cmp-superseded", &[("n", &by.to_string())]))}</span></div>
                    }.into_any()
                } else if crate::md::is_markdown(&col.file_name) {
                    view! { <div class="wm-md" inner_html=crate::md::render(&col.text, (col.span_start as usize, col.span_end as usize))></div> }.into_any()
                } else {
                    let (before, cited, after) = excerpt(&col.text, col.span_start, col.span_end);
                    view! { <div style="font-size: 15px; line-height: 26px">{before}<mark style="background: var(--wm-highlight); color: var(--wm-text-primary)">{cited}</mark>{after}</div> }.into_any()
                };
                view! {
                    <article class="wm-card" style="display: flex; flex-direction: column; gap: var(--wm-space-3); min-width: 0">
                        <div class="wm-source__head"><span class="wm-citation">{col.n}</span>{col.file_name.clone()}</div>
                        <div class="wm-source__loc">{loc}</div>
                        {body}
                    </article>
                }
            }).collect_view()}
        </div>
        {(!c.rows.is_empty()).then(|| {
            let cols = cols.clone();
            let cols2 = cols.clone();
            view! {
                <div class="wm-table-wrap"><table class="wm-table wm-table--grid">
                    <thead><tr>
                        <th>{t.with(|t| t.get("cmp-aspect"))}</th>
                        {cols.iter().map(|col| view! { <th>{stem(&col.file_name)}</th> }).collect_view()}
                    </tr></thead>
                    <tbody>{c.rows.iter().map(|r| {
                        let r = r.clone();
                        let cols = cols2.clone();
                        view! { <tr>
                            <td>{r.aspect.clone()}</td>
                            {cols.iter().map(|col| match r.cells.iter().find(|x| x.n == col.n) {
                                Some(cell) => view! { <td>{cell.text.clone()}</td> }.into_any(),
                                None => view! { <td><span class="wm-badge">{t.with(|t| t.get("cmp-none"))}</span></td> }.into_any(),
                            }).collect_view()}
                        </tr> }
                    }).collect_view()}</tbody>
                </table></div>
            }
        })}
        {(c.removed > 0).then(|| view! {
            <p class="wm-text-small" style="margin: 0; color: var(--wm-text-muted)">{t.with(|t| tr(t, "cmp-dropped", &[("n", &c.removed.to_string())]))}</p>
        })}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_markdown_export_has_a_table_quotes_and_strikes_replaced_text() {
        let md = markdown(&demo(), "Comparison");
        assert!(md.starts_with("# Compare liability clauses"));
        assert!(md.contains("| Aspect | [1] Acme Supply 2024 | [2] Northwind SaaS Terms | [3] Northwind Amendment 2025 |"), "{md}");
        assert!(
            md.contains("| Data-protection losses | Uncapped | — | — |"),
            "{md}"
        );
        assert!(
            md.contains("~~> 12.4 Each party"),
            "replaced text is struck through: {md}"
        );
        assert!(md.contains("**[1] Acme_Supply_2024.pdf, page 14**"), "{md}");
    }
}
