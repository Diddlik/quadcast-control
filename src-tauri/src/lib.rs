mod audio;
mod autostart;
mod device;
mod effect;
mod ngenuity;
mod presets;
mod profiles;
mod i18n;
mod mute;
mod settings;
mod tray;
mod update;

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
    {
        let mut settings = state.settings.lock().unwrap();
        settings.language = language;
        settings::save(&state.path, &settings).map_err(|e| e.to_string())?;
    }
    tray::refresh(&app);
    Ok(ui(language))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must come first: a second launch only shows the running app's window and exits.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show_window(app)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![autostart::ARG]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::UpdateState::default())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            let path = dir.join("settings.json");
            app.manage(SettingsState { settings: Mutex::new(settings::load(&path)), path });
            let presets_path = dir.join("presets.json");
            let presets = presets::load(&presets_path);
            let profiles_path = dir.join("profiles.json");
            let profiles = profiles::load(&profiles_path, &presets);
            app.manage(presets::PresetsState { presets: Mutex::new(presets), path: presets_path });
            app.manage(profiles::ProfilesState { profiles: Mutex::new(profiles), path: profiles_path });
            tray::create(app.handle())?;
            // The window starts hidden; an autostart stays in the tray.
            if !autostart::launched_by_autostart(std::env::args()) {
                tray::show_window(app.handle());
            }
            app.manage(device::spawn(app.handle().clone()));
            profiles::apply_light(app.handle());
            app.manage(mute::spawn(app.handle().clone()));
            ngenuity::spawn(app.handle().clone());
            // The audio thread applies the active profile's audio once it finds the endpoints.
            app.manage(audio::spawn(app.handle().clone()));
            // Mic aus and Stumm may have been read before their state was managed.
            tray::refresh(app.handle());
            update::spawn(app.handle().clone());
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
            autostart::get_autostart,
            autostart::set_autostart,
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
            audio::set_audio_muted,
            profiles::get_profiles,
            profiles::create_profile,
            profiles::rename_profile,
            profiles::delete_profile,
            profiles::switch_profile,
            profiles::set_profile_preset,
            update::get_update,
            update::run_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
