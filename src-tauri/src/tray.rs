use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

use crate::i18n::{strings, Lang};

const TRAY_ID: &str = "main";

fn menu(app: &AppHandle, lang: Lang) -> tauri::Result<Menu<Wry>> {
    let t = strings(lang);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", &t["tray_open"], true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", &t["tray_quit"], true, None::<&str>)?,
        ],
    )
}

pub fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn create(app: &AppHandle, lang: Lang) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip(&strings(lang)["app_title"])
        .menu(&menu(app, lang)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Re-labels the tray menu after a language change.
pub fn set_lang(app: &AppHandle, lang: Lang) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        tray.set_menu(Some(menu(app, lang)?))?;
    }
    Ok(())
}
