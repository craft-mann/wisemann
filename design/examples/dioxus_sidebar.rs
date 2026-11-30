//! Example: the WiseMann sidebar in Dioxus 0.6, using WiseMann classes.
use dioxus::prelude::*;

use crate::design::icons::{icon_svg, Icon};

#[derive(Clone, PartialEq)]
pub struct CollectionItem { pub id: String, pub name: String, pub files: u32 }

#[component]
pub fn Sidebar(collections: Vec<CollectionItem>, current: String, collapsed: bool, model: String, indexed: u32) -> Element {
    rsx! {
        nav { class: "wm-sidebar", "data-state": if collapsed { "collapsed" } else { "expanded" }, aria_label: "Collections",
            div { class: "wm-sidebar__brand",
                span { dangerous_inner_html: icon_svg(Icon::Owl, 24) }
                span { class: "wm-sidebar__brand-name", "WiseMann" }
            }
            div { class: "wm-sidebar__label", { t!("nav-collections") } }
            for c in collections {
                a { class: "wm-nav-item", href: "/c/{c.id}",
                    "aria-current": if c.id == current { "page" } else { "false" },
                    span { dangerous_inner_html: icon_svg(Icon::Collection, 20) }
                    span { "{c.name}" }
                    span { class: "wm-nav-item__count", "{c.files}" }
                }
            }
            button { class: "wm-nav-item", span { dangerous_inner_html: icon_svg(Icon::Plus, 20) } { t!("nav-new-collection") } }
            div { class: "wm-sidebar__footer",
                div { { t!("status-model") } ": {model}" }
                div { { t!("status-indexed", count = indexed) } }
                div { class: "wm-sidebar__status", span { class: "wm-status-dot" } { t!("status-offline") } }
            }
        }
    }
}
