use tauri::{
    image::Image,
    menu::{CheckMenuItem, Menu, MenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

use crate::{audio::Audio, i18n::strings, profiles::ProfilesState};

const TRAY_ID: &str = "main";
const PROFILE_PREFIX: &str = "profile:";
const MIC_OFF: &str = "mic_off";

fn texts(app: &AppHandle) -> std::collections::BTreeMap<String, String> {
    strings(crate::current_lang(app.state::<crate::SettingsState>().settings.lock().unwrap().language))
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let t = texts(app);
    let profiles = app.state::<ProfilesState>().profiles.lock().unwrap().clone();
    let mic = app.try_state::<Audio>().and_then(|a| a.mic());
    let submenu = Submenu::with_id(app, "profiles", &t["tray_profiles"], true)?;
    for p in &profiles.list {
        let id = format!("{PROFILE_PREFIX}{}", p.name);
        submenu.append(&CheckMenuItem::with_id(app, id, &p.name, true, p.name == profiles.active, None::<&str>)?)?;
    }
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", &t["tray_open"], true, None::<&str>)?,
            &submenu,
            &CheckMenuItem::with_id(app, MIC_OFF, &t["tray_mic_off"], mic.is_some(), mic.is_some_and(|l| l.muted), None::<&str>)?,
            &MenuItem::with_id(app, "quit", &t["tray_quit"], true, None::<&str>)?,
        ],
    )?;
    if let Some(u) = crate::update::available(app) {
        let key = if u.installable { "update_install" } else { "update_open_release" };
        let text = format!("{} ({})", t[key], u.version);
        menu.insert(&MenuItem::with_id(app, "update", text, true, None::<&str>)?, 0)?;
    }
    Ok(menu)
}

pub fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip(&texts(app)["app_title"])
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            "update" => crate::update::run(app),
            MIC_OFF => {
                if let Some(audio) = app.try_state::<Audio>() {
                    audio.set_mic_off(!audio.mic_off());
                }
                // The audio thread refreshes once Windows reports the change; until then show the old state.
                refresh(app);
            }
            id => {
                if let Some(name) = id.strip_prefix(PROFILE_PREFIX) {
                    let _ = crate::profiles::switch(app, name);
                }
                // A click toggles the check mark itself; rebuild so it shows the active profile.
                refresh(app);
            }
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

/// Rebuilds the tray menu and icon after a language, profile, Stumm or Mic aus change.
pub fn refresh(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
    let stumm = app.try_state::<crate::mute::Shared>().is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed));
    let mic_off = app.try_state::<Audio>().is_some_and(|a| a.mic_off());
    set_muted(app, shows_muted(stumm, mic_off));
}

/// The tray icon shows stumm while Stumm or Mic aus holds.
fn shows_muted(stumm: bool, mic_off: bool) -> bool {
    stumm || mic_off
}

/// Stumm variant of the tray icon: the app icon in red (brightest channel), transparency kept.
fn muted_rgba(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks(4).flat_map(|p| [p[0].max(p[1]).max(p[2]), 0, 0, p[3]]).collect()
}

/// Switches the tray icon between the normal and the stumm variant.
fn set_muted(app: &AppHandle, muted: bool) {
    let (Some(tray), Some(icon)) = (app.tray_by_id(TRAY_ID), app.default_window_icon()) else {
        return;
    };
    let icon = if muted {
        Image::new_owned(muted_rgba(icon.rgba()), icon.width(), icon.height())
    } else {
        icon.clone()
    };
    let _ = tray.set_icon(Some(icon));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_shows_stumm_for_stumm_or_mic_aus() {
        assert!(!shows_muted(false, false));
        assert!(shows_muted(true, false));
        assert!(shows_muted(false, true));
        assert!(shows_muted(true, true));
    }

    #[test]
    fn muted_icon_is_red_with_same_alpha() {
        let rgba = [255, 255, 255, 255, 0, 0, 255, 0, 40, 200, 90, 128];
        assert_eq!(muted_rgba(&rgba), vec![255, 0, 0, 255, 255, 0, 0, 0, 200, 0, 0, 128]);
    }
}
