//! The parts of WiseMann that live outside its main window (FR-SET-03): the quick-ask window opened by the
//! global shortcut, the menu-bar icon, and opening at login. `apply` makes them match the settings and is safe
//! to call again whenever a setting changes.

use std::str::FromStr;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use wm_types::Settings;

const QUICK: &str = "quick";
const TRAY: &str = "main";
/// `design/logo/wisemann-menubar-template.svg` at 44 px (22 pt at 2x).
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray.png");

/// The quick-ask window, created hidden the first time it is needed: small, undecorated, floating, with a
/// transparent page so its own rounded card is all that shows. It hides itself when it loses focus.
fn quick_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(w) = app.get_webview_window(QUICK) {
        return Ok(w);
    }
    let w = WebviewWindowBuilder::new(
        app,
        QUICK,
        WebviewUrl::App("index.html?window=quick".into()),
    )
    .title("WiseMann")
    .inner_size(420.0, 520.0)
    .resizable(false)
    .decorations(false)
    .transparent(true)
    .shadow(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible(false)
    .build()?;
    let hide = w.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::Focused(false) = e {
            let _ = hide.hide();
        }
    });
    Ok(w)
}

/// Show the quick-ask window over whatever is in front, or hide it if it is already up.
pub fn toggle_quick(app: &AppHandle) {
    let w = match quick_window(app) {
        Ok(w) => w,
        Err(e) => {
            // Ids and error text only; never document content.
            eprintln!("quick window unavailable: {e}");
            return;
        }
    };
    if w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false) {
        let _ = w.hide();
    } else {
        let _ = w.center();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn hide_quick(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(QUICK) {
        let _ = w.hide();
    }
}

/// Bring the main window forward, optionally pointing it at something (`view`: "models"; `thread`: a
/// conversation to open in `collection`).
pub fn open_main(
    app: &AppHandle,
    view: Option<String>,
    collection: Option<String>,
    thread: Option<String>,
) {
    hide_quick(app);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        if view.is_some() || thread.is_some() {
            let _ = w.emit(
                "navigate",
                serde_json::json!({ "view": view, "collection": collection, "thread": thread }),
            );
        }
    }
}

fn register_shortcut(app: &AppHandle, spec: &str) {
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    // "Alt+Space" is the default; an unparsable value from a hand-edited settings file just means no shortcut.
    let Ok(sc) = Shortcut::from_str(spec) else {
        eprintln!("wisemann: ignoring the global shortcut {spec:?}: not a valid shortcut");
        return;
    };
    if let Err(e) = shortcuts.on_shortcut(sc, |app, _, event| {
        if event.state() == ShortcutState::Pressed {
            toggle_quick(app);
        }
    }) {
        // Another app owns it: the window is still reachable from the menu bar.
        eprintln!("wisemann: could not take the global shortcut {spec}: {e}");
    }
}

fn set_tray(app: &AppHandle, show: bool, locale: wm_types::Locale) {
    if !show {
        let _ = app.remove_tray_by_id(TRAY);
        return;
    }
    let s = wm_i18n::Strings::new(locale);
    // Rebuild so a language change shows in the menu.
    let _ = app.remove_tray_by_id(TRAY);
    let build = || -> tauri::Result<()> {
        let ask = MenuItem::with_id(app, "ask", s.get("tray-ask"), true, None::<&str>)?;
        let open = MenuItem::with_id(app, "open", s.get("tray-open"), true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", s.get("tray-quit"), true, None::<&str>)?;
        let menu = Menu::with_items(
            app,
            &[&ask, &open, &PredefinedMenuItem::separator(app)?, &quit],
        )?;
        // The menu-bar icon is the owl as a template image (black on transparent: macOS tints it for light, dark and
        // the highlighted state). The app icon cannot be used for this: it is an opaque square, and a template is drawn
        // from its alpha only, so it showed as a solid block. If the PNG fails to decode, use the app icon as it is.
        let (icon, template) = match tauri::image::Image::from_bytes(TRAY_ICON) {
            Ok(i) => (Some(i), true),
            Err(_) => (app.default_window_icon().cloned(), false),
        };
        let mut tray = TrayIconBuilder::with_id(TRAY)
            .menu(&menu)
            .tooltip("WiseMann")
            .icon_as_template(template)
            .on_menu_event(|app, event| match event.id().as_ref() {
                "ask" => toggle_quick(app),
                "open" => open_main(app, None, None, None),
                "quit" => app.exit(0),
                _ => {}
            });
        if let Some(icon) = icon {
            tray = tray.icon(icon);
        }
        tray.build(app)?;
        Ok(())
    };
    if let Err(e) = build() {
        eprintln!("wisemann: could not create the menu-bar icon: {e}");
    }
}

/// Make the shortcut, the menu-bar icon and the login item match `settings`.
pub fn apply(app: &AppHandle, settings: &Settings) {
    register_shortcut(app, &settings.global_shortcut);
    set_tray(app, settings.menu_bar, settings.locale);
    let launch = app.autolaunch();
    let enabled = launch.is_enabled().unwrap_or(false);
    if settings.open_at_login && !enabled {
        let _ = launch.enable();
    } else if !settings.open_at_login && enabled {
        let _ = launch.disable();
    }
}
