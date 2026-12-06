//! Profiles: the three audio controls with their switches plus one preset, and the rules for changing them.

use std::{path::{Path, PathBuf}, sync::Mutex};

use tauri::{AppHandle, Emitter, Manager, State};

use crate::{audio, device, presets::{Presets, PresetsState}};

#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "camelCase")]
pub enum Error {
    EmptyName,
    NameTaken,
    NotFound,
    LastProfile,
    Active,
    /// Writing the profiles file failed.
    Save(String),
}

#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    pub name: String,
    /// Name of the preset (built-in or own).
    pub preset: String,
    /// `None` per channel: not recorded yet, so it is not applied.
    pub audio: audio::Settings,
}

#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct Profiles {
    pub list: Vec<Profile>,
    /// Name of the active profile; always one of `list`.
    pub active: String,
    /// Switches whose audio the audio thread has not applied yet; levels read meanwhile
    /// still belong to the profile before, so nothing is recorded.
    #[serde(skip)]
    pending_applies: u32,
}

impl Default for Profiles {
    fn default() -> Self {
        let name = "Standard".to_string();
        let first = Profile { name: name.clone(), preset: "Solid".into(), audio: audio::Settings::default() };
        Self { list: vec![first], active: name, pending_applies: 0 }
    }
}

impl Profiles {
    pub fn active(&self) -> &Profile {
        self.list.iter().find(|p| p.name == self.active).expect("active profile exists")
    }

    fn active_mut(&mut self) -> &mut Profile {
        let i = self.position(&self.active.clone()).expect("active profile exists");
        &mut self.list[i]
    }

    fn position(&self, name: &str) -> Result<usize, Error> {
        self.list.iter().position(|p| p.name == name).ok_or(Error::NotFound)
    }

    /// Trimmed name that is not empty and not used by any profile other than `except` (ignoring case).
    fn free_name(&self, name: &str, except: Option<&str>) -> Result<String, Error> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let taken = |other: &str| Some(other) != except && other.to_lowercase() == name.to_lowercase();
        if self.list.iter().any(|p| taken(&p.name)) {
            return Err(Error::NameTaken);
        }
        Ok(name.into())
    }

    /// A new profile with the active profile's preset and audio.
    pub fn create(&mut self, name: &str) -> Result<(), Error> {
        let name = self.free_name(name, None)?;
        let profile = Profile { name, ..self.active().clone() };
        self.list.push(profile);
        Ok(())
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), Error> {
        let i = self.position(old)?;
        let new = self.free_name(new, Some(old))?;
        if self.active == old {
            self.active = new.clone();
        }
        self.list[i].name = new;
        Ok(())
    }

    pub fn delete(&mut self, name: &str) -> Result<(), Error> {
        let i = self.position(name)?;
        if self.list.len() == 1 {
            return Err(Error::LastProfile);
        }
        if self.active == name {
            return Err(Error::Active);
        }
        self.list.remove(i);
        Ok(())
    }

    /// Names of the profiles other than the active one that use the preset.
    pub fn used_by_inactive(&self, preset: &str) -> Vec<String> {
        self.list.iter().filter(|p| p.preset == preset && p.name != self.active).map(|p| p.name.clone()).collect()
    }

    /// Follows a preset rename.
    pub fn rename_preset(&mut self, old: &str, new: &str) {
        for p in self.list.iter_mut().filter(|p| p.preset == old) {
            p.preset = new.into();
        }
    }

    pub fn set_preset(&mut self, preset: &str) {
        self.active_mut().preset = preset.into();
    }

    /// Stores the present channels in the active profile; returns whether anything changed.
    pub fn record(&mut self, now: &audio::AudioState) -> bool {
        if self.pending_applies > 0 {
            return false;
        }
        let audio = &mut self.active_mut().audio;
        let before = *audio;
        let setting = |l: audio::Level| audio::Setting { slider: l.slider, muted: l.muted };
        for (stored, level) in [(&mut audio.mic, now.mic), (&mut audio.headphone, now.headphone), (&mut audio.monitoring, now.monitoring)] {
            if let Some(l) = level {
                *stored = Some(setting(l));
            }
        }
        *audio != before
    }

    /// The audio thread is told to apply the new profile; see `applied`.
    pub fn switch(&mut self, name: &str) -> Result<(), Error> {
        self.position(name)?;
        self.active = name.into();
        self.pending_applies += 1;
        Ok(())
    }

    /// The audio thread applied a switched-to profile.
    pub fn applied(&mut self) {
        self.pending_applies = self.pending_applies.saturating_sub(1);
    }
}

/// Missing or unreadable file gives the default profile; an unknown active profile becomes the first one.
/// The removed built-in Rainbow becomes Cycle, unless `presets` has an own preset called Rainbow.
pub fn load(path: &Path, presets: &Presets) -> Profiles {
    let mut p: Profiles = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|p: &Profiles| !p.list.is_empty())
        .unwrap_or_default();
    if p.position(&p.active.clone()).is_err() {
        p.active = p.list[0].name.clone();
    }
    if !presets.all().iter().any(|n| n.name == "Rainbow") {
        p.rename_preset("Rainbow", "Cycle");
    }
    p
}

pub fn save(path: &Path, profiles: &Profiles) -> std::io::Result<()> {
    crate::settings::save_json(path, profiles)
}

pub struct ProfilesState {
    pub path: PathBuf,
    pub profiles: Mutex<Profiles>,
}

/// Saves a changed copy and tells the window and the tray; on any error nothing changes.
fn change(app: &AppHandle, f: impl FnOnce(&mut Profiles) -> Result<(), Error>) -> Result<Profiles, Error> {
    let state = app.state::<ProfilesState>();
    let mut profiles = state.profiles.lock().unwrap();
    let mut next = profiles.clone();
    f(&mut next)?;
    save(&state.path, &next).map_err(|e| Error::Save(e.to_string()))?;
    *profiles = next.clone();
    drop(profiles);
    let _ = app.emit("profiles-changed", &next);
    crate::tray::refresh(app);
    Ok(next)
}

/// Audio settings of the active profile, applied when the microphone (re)appears.
pub fn active_audio(app: &AppHandle) -> audio::Settings {
    app.state::<ProfilesState>().profiles.lock().unwrap().active().audio
}

/// Stores a change of the audio controls (also one made in Windows) in the active profile, in memory only;
/// returns whether anything changed. `save_recorded` writes it once the controls rest.
pub fn record(app: &AppHandle, now: &audio::AudioState) -> bool {
    app.state::<ProfilesState>().profiles.lock().unwrap().record(now)
}

/// Saves and announces what `record` stored.
pub fn save_recorded(app: &AppHandle) {
    let state = app.state::<ProfilesState>();
    let profiles = state.profiles.lock().unwrap().clone();
    if let Err(e) = save(&state.path, &profiles) {
        eprintln!("saving profiles failed: {e}");
    }
    let _ = app.emit("profiles-changed", &profiles);
}

/// The audio thread applied a switched-to profile; recording resumes once none is pending.
pub fn applied(app: &AppHandle) {
    app.state::<ProfilesState>().profiles.lock().unwrap().applied();
}

pub fn used_by_inactive(app: &AppHandle, preset: &str) -> Vec<String> {
    app.state::<ProfilesState>().profiles.lock().unwrap().used_by_inactive(preset)
}

pub fn rename_preset(app: &AppHandle, old: &str, new: &str) -> Result<(), Error> {
    change(app, |p| Ok(p.rename_preset(old, new))).map(|_| ())
}

/// Shows the active profile's preset on the microphone; an unknown preset leaves the light as it is.
pub fn apply_light(app: &AppHandle) {
    let name = app.state::<ProfilesState>().profiles.lock().unwrap().active().preset.clone();
    let all = app.state::<PresetsState>().presets.lock().unwrap().all();
    if let Some(p) = all.into_iter().find(|p| p.name == name) {
        app.state::<device::Shared>().lock().unwrap().preset = p.preset.clone();
        let _ = app.emit("profile-applied", p.preset);
    }
}

/// Makes `name` the active profile and applies its light and audio.
pub fn switch(app: &AppHandle, name: &str) -> Result<Profiles, Error> {
    let profiles = change(app, |p| p.switch(name))?;
    apply_light(app);
    app.state::<audio::Audio>().apply(profiles.active().audio);
    Ok(profiles)
}

#[tauri::command]
pub fn get_profiles(state: State<ProfilesState>) -> Profiles {
    state.profiles.lock().unwrap().clone()
}

#[tauri::command]
pub fn create_profile(app: AppHandle, name: String) -> Result<Profiles, Error> {
    change(&app, |p| p.create(&name))
}

#[tauri::command]
pub fn rename_profile(app: AppHandle, old: String, new: String) -> Result<Profiles, Error> {
    change(&app, |p| p.rename(&old, &new))
}

#[tauri::command]
pub fn delete_profile(app: AppHandle, name: String) -> Result<Profiles, Error> {
    change(&app, |p| p.delete(&name))
}

#[tauri::command]
pub fn switch_profile(app: AppHandle, name: String) -> Result<Profiles, Error> {
    switch(&app, &name)
}

/// The user picked a preset: the active profile keeps it.
#[tauri::command]
pub fn set_profile_preset(app: AppHandle, name: String) -> Result<Profiles, Error> {
    change(&app, |p| Ok(p.set_preset(&name)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::built_ins;

    #[test]
    fn there_is_always_a_profile_and_it_is_active() {
        let p = Profiles::default();
        assert_eq!(p.list.len(), 1);
        assert_eq!(p.active().name, p.active);
        assert_eq!(p.active().preset, "Solid");
    }

    fn names(p: &Profiles) -> Vec<&str> {
        p.list.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn new_profiles_copy_the_active_one_and_need_a_unique_name() {
        let mut p = Profiles::default();
        p.list[0].preset = "Sun".into();
        p.list[0].audio.mic = Some(audio::Setting { slider: 70, muted: false });
        p.create("  Gaming ").unwrap();
        assert_eq!(names(&p), ["Standard", "Gaming"]);
        assert_eq!(p.list[1].preset, "Sun");
        assert_eq!(p.list[1].audio, p.list[0].audio);
        assert_eq!(p.active, "Standard", "creating does not switch");

        assert_eq!(p.create("gaming"), Err(Error::NameTaken));
        assert_eq!(p.create(" "), Err(Error::EmptyName));
        assert_eq!(p.list.len(), 2);
    }

    #[test]
    fn renaming_the_active_profile_keeps_it_active() {
        let mut p = Profiles::default();
        p.create("Gaming").unwrap();
        assert_eq!(p.rename("Gaming", "standard"), Err(Error::NameTaken));
        assert_eq!(p.rename("Gaming", ""), Err(Error::EmptyName));
        assert_eq!(p.rename("Nope", "X"), Err(Error::NotFound));
        p.rename("Standard", "Arbeit").unwrap();
        assert_eq!(names(&p), ["Arbeit", "Gaming"]);
        assert_eq!(p.active, "Arbeit");
        p.rename("Gaming", "GAMING").unwrap();
        assert_eq!(names(&p), ["Arbeit", "GAMING"]);
    }

    #[test]
    fn the_last_and_the_active_profile_cannot_be_deleted() {
        let mut p = Profiles::default();
        assert_eq!(p.delete("Standard"), Err(Error::LastProfile));
        p.create("Gaming").unwrap();
        assert_eq!(p.delete("Standard"), Err(Error::Active));
        assert_eq!(p.delete("Nope"), Err(Error::NotFound));
        p.delete("Gaming").unwrap();
        assert_eq!(names(&p), ["Standard"]);
    }

    #[test]
    fn switching_makes_another_profile_active() {
        let mut p = Profiles::default();
        p.create("Gaming").unwrap();
        assert_eq!(p.switch("Nope"), Err(Error::NotFound));
        p.switch("Gaming").unwrap();
        assert_eq!(p.active().name, "Gaming");
        p.delete("Standard").unwrap();
    }

    #[test]
    fn presets_know_which_profiles_use_them_and_renames_follow() {
        let mut p = Profiles::default();
        p.set_preset("Rot");
        p.create("Gaming").unwrap();
        p.create("Arbeit").unwrap();
        p.switch("Arbeit").unwrap();
        p.set_preset("Cycle");
        assert_eq!(p.list[2].preset, "Cycle");
        assert_eq!(p.used_by_inactive("Rot"), ["Standard", "Gaming"]);
        assert!(p.used_by_inactive("Sun").is_empty());

        p.rename_preset("Rot", "Dunkelrot");
        assert_eq!(p.used_by_inactive("Dunkelrot"), ["Standard", "Gaming"]);
        assert!(p.used_by_inactive("Rot").is_empty());
    }

    #[test]
    fn only_inactive_profiles_keep_a_preset_from_being_deleted() {
        let mut p = Profiles::default();
        p.set_preset("Rot");
        assert!(p.used_by_inactive("Rot").is_empty(), "the active profile falls back instead");
        p.create("Gaming").unwrap();
        assert_eq!(p.used_by_inactive("Rot"), ["Gaming"]);
    }

    fn level(slider: u8, muted: bool) -> Option<audio::Level> {
        Some(audio::Level { slider, db: -10.0, muted })
    }

    #[test]
    fn audio_changes_are_recorded_in_the_active_profile_only() {
        let mut p = Profiles::default();
        p.create("Gaming").unwrap();
        let now = audio::AudioState { mic: level(40, true), headphone: level(60, false), monitoring: None };
        assert!(p.record(&now));
        let set = |slider, muted| Some(audio::Setting { slider, muted });
        let want = audio::Settings { mic: set(40, true), headphone: set(60, false), monitoring: None };
        assert_eq!(p.active().audio, want);
        assert_eq!(p.list[1].audio, audio::Settings::default());
        assert!(!p.record(&now), "nothing new");

        // A missing channel (unplugged) keeps what the profile had.
        assert!(!p.record(&audio::AudioState::default()));
        assert_eq!(p.active().audio, want);
    }

    #[test]
    fn levels_read_before_a_switch_is_applied_are_not_recorded_in_the_new_profile() {
        let mut p = Profiles::default();
        p.create("Gaming").unwrap();
        p.switch("Gaming").unwrap();
        // Still the levels of Standard: the audio thread has not applied Gaming yet.
        let old = audio::AudioState { mic: level(40, false), ..Default::default() };
        assert!(!p.record(&old));
        assert_eq!(p.active().audio, audio::Settings::default());

        p.applied();
        assert!(p.record(&old));
        assert_eq!(p.active().audio.mic, Some(audio::Setting { slider: 40, muted: false }));
    }

    #[test]
    fn profiles_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("qc-profiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("profiles.json");
        assert_eq!(load(&path, &Presets::default()), Profiles::default());

        let mut p = Profiles::default();
        p.create("Gaming").unwrap();
        p.switch("Gaming").unwrap();
        p.applied();
        p.set_preset("Sun");
        p.record(&audio::AudioState { mic: level(55, false), headphone: None, monitoring: level(10, true) });
        save(&path, &p).unwrap();
        assert_eq!(load(&path, &Presets::default()), p);

        // A file without profiles or with an unknown active one still gives a usable active profile.
        std::fs::write(&path, r#"{"list":[],"active":"X"}"#).unwrap();
        assert_eq!(load(&path, &Presets::default()), Profiles::default());
        p.active = "Weg".into();
        save(&path, &p).unwrap();
        assert_eq!(load(&path, &Presets::default()).active, "Standard");
    }

    #[test]
    fn profiles_using_the_removed_rainbow_preset_load_with_cycle() {
        let dir = std::env::temp_dir().join(format!("qc-profiles-rainbow-{}", std::process::id()));
        let path = dir.join("profiles.json");
        let mut p = Profiles::default();
        p.create("Gaming").unwrap();
        p.list[1].preset = "Rainbow".into();
        save(&path, &p).unwrap();

        let loaded = load(&path, &Presets::default());
        assert_eq!(loaded.list[1].preset, "Cycle");
        assert_eq!(loaded.list[0].preset, "Solid");

        // An own preset that is now called Rainbow is kept.
        let mut own = Presets::default();
        own.create("Rainbow", built_ins()[0].preset.clone()).unwrap();
        assert_eq!(load(&path, &own).list[1].preset, "Rainbow");
    }
}
