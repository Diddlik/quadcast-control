//! Preset library: built-in presets plus the user's own, with the rules for changing them.

use std::{path::{Path, PathBuf}, sync::Mutex};

use tauri::{AppHandle, State};

use crate::effect::{Colors, Effect, Preset};

#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedPreset {
    pub name: String,
    pub preset: Preset,
}

#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "camelCase")]
pub enum Error {
    EmptyName,
    NameTaken,
    ReadOnly,
    NotFound,
    /// Names of the profiles that still use the preset.
    InUse(Vec<String>),
    /// Writing the presets file failed.
    Save(String),
}

/// The user's own presets; built-ins are not stored.
#[derive(Debug, Default, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct Presets {
    pub custom: Vec<NamedPreset>,
}

/// One read-only preset per effect, at the default speed. Solid and Breathing use 95 % like NGENUITY.
pub fn built_ins() -> Vec<NamedPreset> {
    let named = |name: &str, effect, brightness, colors| NamedPreset {
        name: name.into(),
        preset: Preset { effect, speed: 50, brightness, colors },
    };
    vec![
        named("Solid", Effect::Solid, 95, Colors::Same(vec![[255, 255, 255]])),
        named("Breathing", Effect::Breathing, 95, Colors::Same(vec![[255, 0, 0]])),
        named("Cycle", Effect::Cycle, 100, Colors::Same(vec![])),
        named("Confetti", Effect::Confetti, 100, Colors::Same(vec![])),
        named("Sun", Effect::Sun, 100, Colors::Same(vec![])),
        named("Twilight", Effect::Twilight, 100, Colors::Same(vec![])),
    ]
}

fn is_built_in(name: &str) -> bool {
    built_ins().iter().any(|p| p.name == name)
}

impl Presets {
    /// Built-ins first, then the user's own presets.
    pub fn all(&self) -> Vec<NamedPreset> {
        built_ins().into_iter().chain(self.custom.iter().cloned()).collect()
    }

    /// Trimmed name that is not empty and not used by any preset other than `except` (ignoring case).
    fn free_name(&self, name: &str, except: Option<&str>) -> Result<String, Error> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        let taken = |other: &str| Some(other) != except && other.to_lowercase() == name.to_lowercase();
        if self.all().iter().any(|p| taken(&p.name)) {
            return Err(Error::NameTaken);
        }
        Ok(name.into())
    }

    pub fn create(&mut self, name: &str, preset: Preset) -> Result<(), Error> {
        let name = self.free_name(name, None)?;
        self.custom.push(NamedPreset { name, preset });
        Ok(())
    }

    pub fn duplicate(&mut self, source: &str, name: &str) -> Result<(), Error> {
        let preset = self.all().into_iter().find(|p| p.name == source).ok_or(Error::NotFound)?.preset;
        self.create(name, preset)
    }

    fn position(&self, name: &str) -> Result<usize, Error> {
        if is_built_in(name) {
            return Err(Error::ReadOnly);
        }
        self.custom.iter().position(|p| p.name == name).ok_or(Error::NotFound)
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), Error> {
        let i = self.position(old)?;
        self.custom[i].name = self.free_name(new, Some(old))?;
        Ok(())
    }

    /// `used_by`: names of the profiles that use this preset (ticket 11); deleting is refused while any do.
    pub fn delete(&mut self, name: &str, used_by: &[String]) -> Result<(), Error> {
        let i = self.position(name)?;
        if !used_by.is_empty() {
            return Err(Error::InUse(used_by.to_vec()));
        }
        self.custom.remove(i);
        Ok(())
    }
}

/// Missing or unreadable file gives no own presets.
pub fn load(path: &Path) -> Presets {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, presets: &Presets) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(presets)?)
}

pub struct PresetsState {
    pub path: PathBuf,
    pub presets: Mutex<Presets>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    built_in: Vec<NamedPreset>,
    custom: Vec<NamedPreset>,
}

fn library(presets: &Presets) -> Library {
    Library { built_in: built_ins(), custom: presets.custom.clone() }
}

/// Applies `f`, writes the file, then runs `follow` (the profiles' side) while the presets stay locked.
/// On any error nothing changes; a failed `follow` puts the file back.
fn change(
    state: &PresetsState,
    f: impl FnOnce(&mut Presets) -> Result<(), Error>,
    follow: impl FnOnce() -> Result<(), String>,
) -> Result<Library, Error> {
    let mut presets = state.presets.lock().unwrap();
    let mut next = presets.clone();
    f(&mut next)?;
    save(&state.path, &next).map_err(|e| Error::Save(e.to_string()))?;
    if let Err(e) = follow() {
        let _ = save(&state.path, &presets);
        return Err(Error::Save(e));
    }
    *presets = next;
    Ok(library(&presets))
}

#[tauri::command]
pub fn get_presets(state: State<PresetsState>) -> Library {
    library(&state.presets.lock().unwrap())
}

#[tauri::command]
pub fn create_preset(state: State<PresetsState>, name: String, preset: Preset) -> Result<Library, Error> {
    change(&state, |p| p.create(&name, preset), || Ok(()))
}

#[tauri::command]
pub fn duplicate_preset(state: State<PresetsState>, source: String, name: String) -> Result<Library, Error> {
    change(&state, |p| p.duplicate(&source, &name), || Ok(()))
}

/// Profiles follow; the library stores the name trimmed.
#[tauri::command]
pub fn rename_preset(app: AppHandle, state: State<PresetsState>, old: String, new: String) -> Result<Library, Error> {
    let follow = || crate::profiles::rename_preset(&app, &old, new.trim()).map_err(|e| format!("{e:?}"));
    change(&state, |p| p.rename(&old, &new), follow)
}

/// Only other profiles keep a preset from being deleted; the active one falls back to the first built-in.
#[tauri::command]
pub fn delete_preset(app: AppHandle, state: State<PresetsState>, name: String) -> Result<Library, Error> {
    let fallback = built_ins().swap_remove(0).name;
    let follow = || crate::profiles::rename_preset(&app, &name, &fallback).map_err(|e| format!("{e:?}"));
    // The profiles are read under the presets lock, so no profile can pick the preset in between.
    let library = change(&state, |p| p.delete(&name, &crate::profiles::used_by_inactive(&app, &name)), follow)?;
    crate::profiles::apply_light(&app);
    Ok(library)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::Effect;

    #[test]
    fn one_built_in_per_effect_and_they_are_read_only() {
        let effects: Vec<Effect> = built_ins().iter().map(|p| p.preset.effect).collect();
        assert_eq!(effects, [Effect::Solid, Effect::Breathing, Effect::Cycle, Effect::Confetti, Effect::Sun, Effect::Twilight]);
        assert!(built_ins().iter().all(|p| p.preset.speed == 50), "default speed gives the measured periods");

        let mut presets = Presets::default();
        assert_eq!(presets.rename("Twilight", "Mine"), Err(Error::ReadOnly));
        assert_eq!(presets.delete("Twilight", &[]), Err(Error::ReadOnly));
    }

    fn red() -> Preset {
        Preset { effect: Effect::Solid, speed: 50, brightness: 80, colors: Colors::Same(vec![[255, 0, 0]]) }
    }

    fn names(p: &Presets) -> Vec<String> {
        p.all().into_iter().map(|p| p.name).collect()
    }

    #[test]
    fn created_presets_follow_the_built_ins_and_need_a_unique_name() {
        let mut p = Presets::default();
        p.create("  Rot ", red()).unwrap();
        assert_eq!(names(&p), ["Solid", "Breathing", "Cycle", "Confetti", "Sun", "Twilight", "Rot"]);
        assert_eq!(p.all()[6].preset, red());

        assert_eq!(p.create("rot", red()), Err(Error::NameTaken));
        assert_eq!(p.create("SUN", red()), Err(Error::NameTaken));
        assert_eq!(p.create("   ", red()), Err(Error::EmptyName));
        assert_eq!(p.custom.len(), 1);
    }

    #[test]
    fn duplicating_copies_any_preset_under_a_new_name() {
        let mut p = Presets::default();
        p.duplicate("Sun", "Meine Sonne").unwrap();
        assert_eq!(p.all()[6].preset, built_ins()[4].preset);
        assert_eq!(p.duplicate("Sun", "meine sonne"), Err(Error::NameTaken));
        assert_eq!(p.duplicate("Gibt es nicht", "X"), Err(Error::NotFound));
    }

    #[test]
    fn own_presets_can_be_renamed_to_a_free_name() {
        let mut p = Presets::default();
        p.create("Rot", red()).unwrap();
        p.create("Blau", red()).unwrap();
        assert_eq!(p.rename("Rot", "Blau"), Err(Error::NameTaken));
        assert_eq!(p.rename("Rot", "Solid"), Err(Error::NameTaken));
        assert_eq!(p.rename("Rot", ""), Err(Error::EmptyName));
        assert_eq!(p.rename("Grün", "X"), Err(Error::NotFound));
        p.rename("Rot", "Dunkelrot").unwrap();
        // Changing only the case of its own name is allowed.
        p.rename("Blau", "BLAU").unwrap();
        assert_eq!(names(&p)[6..], ["Dunkelrot", "BLAU"]);
    }

    #[test]
    fn own_presets_can_be_deleted_unless_a_profile_uses_them() {
        let mut p = Presets::default();
        p.create("Rot", red()).unwrap();
        assert_eq!(p.delete("Rot", &["Gaming".into()]), Err(Error::InUse(vec!["Gaming".into()])));
        p.delete("Rot", &[]).unwrap();
        assert!(p.custom.is_empty());
        assert_eq!(p.delete("Rot", &[]), Err(Error::NotFound));
    }

    #[test]
    fn a_failed_follow_up_leaves_presets_and_file_as_they_were() {
        let dir = std::env::temp_dir().join(format!("qc-presets-follow-{}", std::process::id()));
        let path = dir.join("presets.json");
        let mut p = Presets::default();
        p.create("Rot", red()).unwrap();
        save(&path, &p).unwrap();
        let state = PresetsState { path: path.clone(), presets: Mutex::new(p.clone()) };

        let result = change(&state, |p| p.rename("Rot", "Blau"), || Err("profiles not saved".into()));
        assert_eq!(result.err(), Some(Error::Save("profiles not saved".into())));
        assert_eq!(*state.presets.lock().unwrap(), p);
        assert_eq!(load(&path), p);

        change(&state, |p| p.rename("Rot", "Blau"), || Ok(())).unwrap();
        assert_eq!(names(&load(&path))[6..], ["Blau"]);
    }

    #[test]
    fn own_presets_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("qc-presets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("presets.json");
        assert_eq!(load(&path), Presets::default());

        let mut p = Presets::default();
        p.create("Rot", red()).unwrap();
        p.duplicate("Cycle", "Bunt").unwrap();
        save(&path, &p).unwrap();
        assert_eq!(load(&path), p);
    }
}
