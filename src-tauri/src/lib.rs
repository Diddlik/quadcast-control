mod audio;
mod device;
mod effect;
mod ngenuity;
mod presets;
mod i18n;
mod mute;
mod settings;
mod tray;

use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WindowEvent};

use i18n::Lang;
use settings::Settings;

struct SettingsState {
    path: PathBuf,
    settings: Mutex<Settings>,
}

fn current_lang(choice: Option<Lang>) -> Lang {
    i18n::resolve(choice, sys_locale::get_locale().as_deref())
}

#[derive(Serialize)]
struct Ui {
    /// The user's choice; `None` means system language.
    language: Option<Lang>,
    lang: Lang,
    strings: BTreeMap<String, String>,
}

fn ui(choice: Option<Lang>) -> Ui {
    let lang = current_lang(choice);
    Ui { language: choice, lang, strings: i18n::strings(lang) }
}

#[tauri::command]
fn get_ui(state: State<SettingsState>) -> Ui {
    ui(state.settings.lock().unwrap().language)
}

#[tauri::command]
fn set_language(
    app: AppHandle,
    state: State<SettingsState>,
    language: Option<Lang>,
) -> Result<Ui, String> {
    let mut settings = state.settings.lock().unwrap();
    settings.language = language;
    settings::save(&state.path, &settings).map_err(|e| e.to_string())?;
    tray::set_lang(&app, current_lang(language)).map_err(|e| e.to_string())?;
    Ok(ui(language))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let path = app.path().app_config_dir()?.join("settings.json");
            let settings = settings::load(&path);
            tray::create(app.handle(), current_lang(settings.language))?;
            app.manage(device::spawn(app.handle().clone()));
            app.manage(mute::spawn(app.handle().clone()));
            ngenuity::spawn(app.handle().clone());
            let presets_path = app.path().app_config_dir()?.join("presets.json");
            app.manage(presets::PresetsState { presets: Mutex::new(presets::load(&presets_path)), path: presets_path });
            app.manage(audio::spawn(app.handle().clone()));
            app.manage(SettingsState { path, settings: Mutex::new(settings) });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app running in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_ui,
            set_language,
            device::get_device_state,
            device::set_preset,
            mute::get_muted,
            ngenuity::ngenuity_running,
            presets::get_presets,
            presets::create_preset,
            presets::duplicate_preset,
            presets::rename_preset,
            presets::delete_preset,
            audio::get_audio_state,
            audio::set_audio_slider,
            audio::set_audio_muted
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
